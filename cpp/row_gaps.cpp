#include "row_gaps.h"

#include "colour.h"
#include "dom.h"
#include "geometry.h"
#include "hidden.h"
#include "text.h"

#include <algorithm>
#include <climits>
#include <functional>
#include <map>
#include <string>
#include <vector>

using namespace litehtml;

namespace cg
{
namespace
{
struct Shown
{
    int first = INT_MAX, last = INT_MIN;
    // The lines the mail made, by its blocks and breaks, not by wrapping.
    int lines = 0;
    // Those lines with a run broken by `<br>` as one: prose breaks its own.
    int blocks = 0;
    // Of the tags of the blocks in it: equal for two cards of one kind.
    size_t shape = 0;
    // A border or a fill draws inside it.
    bool drawn = false;
    bool code = false;

    [[nodiscard]] bool any() const { return first <= last; }
    void take(const Shown& in)
    {
        first = std::min(first, in.first);
        last = std::max(last, in.last);
        drawn = drawn || in.drawn;
        code = code || in.code;
    }
};

struct Part
{
    element::ptr el;
    Shown shown;
};

// Two rows are as often a pair of columns as a list.
const int LIST_ROWS = 3;

size_t mixed(size_t into, size_t with) { return into ^ (with + 0x9e3779b9U + (into << 6U) + (into >> 2U)); }

bool draws(const element::ptr& el)
{
    const css_borders& b = el->css().get_borders();
    web_color fill = fill_of(el);
    // Cells filled white one by one are no stripes.
    return (fill.alpha && !alike(rgb(fill), 0xFFFFFF)) || shown(b.top) || shown(b.bottom);
}

// A row, or a box in the flow that is no paragraph: prose in blocks of one
// shape is spaced as the mail spaced it.
bool may_be_card(const element::ptr& el)
{
    style_display d = el->css().get_display();
    if(tag_is(el, "tr")) return true;
    return (d == display_block || d == display_table) && el->css().get_float() == float_none && !tag_is(el, "p") &&
           !tag_is(el, "tbody") && !cell_tag(el);
}

// Between two cards in fills of their own the row is of neither.
void push_down(const element::ptr& el)
{
    css_margins m = el->css().get_margins();
    m.top.set_value(px_or(m.top, 0) + CH, css_units_px);
    el->css().set_margins(m);
}

void pad_top(const element::ptr& el)
{
    css_properties& css = el->css();
    css_margins p = css.get_padding();
    p.top.set_value(px_or(p.top, 0) + CH, css_units_px);
    css.set_padding(p);
}

bool unpad(const element::ptr& row, css_length css_margins::* side)
{
    bool changed = false;
    for(auto& c : cells_of(row))
    {
        css_margins p = c->css().get_padding();
        if(px_or(p.*side, 0) <= 0) continue;
        (p.*side).set_value(0, css_units_px);
        c->css().set_padding(p);
        changed = true;
    }

    return changed;
}

class Gaps
{
  public:
    bool changed = false;

    Shown settle(const element::ptr& el)
    {
        Shown out;
        if(unseen(el)) return out;
        if(el->is_text() || el->is_replaced()) return leaf(el);

        out.code = el->css().get_white_space() == white_space_pre;
        std::vector<Part> parts;
        for(auto& child : el->children())
        {
            Shown in = settle(child);
            out.take(in);
            if(in.any() || tag_is(child, "br")) parts.push_back({child, in});
        }

        out.lines = lines_of(parts, &Shown::lines, true);
        out.blocks = lines_of(parts, &Shown::blocks, false);
        out.shape = shape_of(el, parts);
        out.drawn = out.drawn || draws(el);
        part_cards(parts);
        if(tag_is(el, "tr")) rows[el.get()] = out;
        if(tag_is(el, "table") && !spanned(el, "rowspan")) close_list(el);
        return out;
    }

  private:
    static Shown leaf(const element::ptr& el)
    {
        Shown out;
        std::string text;
        if(el->is_text()) el->get_text(text);
        if((el->is_text() && squeezed(text).empty()) || !el->get_render_item()) return out;
        position p = el->get_placement();
        if(float(p.width) <= 0 || float(p.height) <= 0) return out;
        span(p.y, p.height, CH, out.first, out.last);
        out.lines = out.blocks = 1;
        return out;
    }

    // Boxes side by side share their lines; blocks and breaks add theirs.
    static int lines_of(const std::vector<Part>& parts, int Shown::* own, bool breaks)
    {
        int lines = 0, open = 0;
        for(auto& [el, in] : parts)
        {
            style_display d = el->css().get_display();
            bool in_line = el->is_text() || d == display_inline || el->is_inline_box() || el->is_float() ||
                           d == display_table_cell || el->is_replaced();
            if(in_line && !tag_is(el, "br"))
            {
                open = std::max(open, in.*own);
                continue;
            }

            if(tag_is(el, "br") && !breaks) continue;
            lines += open + in.*own;
            open = 0;
        }

        return lines + open;
    }

    static size_t shape_of(const element::ptr& el, const std::vector<Part>& parts)
    {
        size_t shape = std::hash<std::string>{}(el->get_tagName()), before = 0;
        for(auto& [child, in] : parts)
        {
            if(child->is_text() || child->css().get_display() == display_inline || in.shape == before) continue;
            before = in.shape;
            shape = mixed(shape, in.shape);
        }

        return shape;
    }

    void part_cards(const std::vector<Part>& parts)
    {
        const Part* before = nullptr;
        for(auto& part : parts)
        {
            const Shown& in = part.shown;
            int made = tag_is(part.el, "tr") ? in.lines : in.blocks;
            bool card = may_be_card(part.el) && made > 1 && in.last > in.first && !in.code;
            if(card && before && before->shown.shape == in.shape && in.first == before->shown.last + 1)
            {
                // A row stacked in a narrow pane is a block (`stacking.cpp`).
                bool row = part.el->css().get_display() == display_table_row;
                bool own = filled(part.el) && !alike(rgb(fill_of(part.el)), rgb(fill_of(before->el)));
                if(own && !row) push_down(part.el);
                else if(!row) pad_top(part.el);
                else
                    for(auto& c : cells_of(part.el)) pad_top(c);
                changed = true;
            }

            before = card ? &part : nullptr;
        }
    }

    // Rows of one shown cell are a mail's paragraphs, not its list.
    void close_list(const element::ptr& table)
    {
        std::vector<element::ptr> list;
        int items = 0, gap = -1;
        const Shown* above = nullptr;
        for(auto& row : rows_of(table))
        {
            const Shown& in = rows[row.get()];
            if(!in.any()) continue;
            if(in.first != in.last || in.drawn || in.code) return;
            auto cells = cells_of(row);
            bool item = std::count_if(cells.begin(), cells.end(), worded) > 1;
            // Uneven gaps group the rows: a value stands right under its label.
            if(item && above)
            {
                if(int own = in.first - above->last - 1; gap >= 0 && own != gap) return;
                else gap = own;
            }

            above = item ? &in : nullptr;
            items += item;
            list.push_back(item ? row : nullptr);
        }

        if(items < LIST_ROWS) return;

        for(size_t i = 1; i < list.size(); i++)
        {
            if(!list[i - 1] || !list[i]) continue;
            changed = unpad(list[i - 1], &css_margins::bottom) || changed;
            changed = unpad(list[i], &css_margins::top) || changed;
        }
    }

    // What each table row shows, for its table, whose sections split them.
    std::map<const element*, Shown> rows;
};
} // namespace

bool settle_row_gaps(const element::ptr& root)
{
    Gaps gaps;
    gaps.settle(root);
    return gaps.changed;
}
} // namespace cg
