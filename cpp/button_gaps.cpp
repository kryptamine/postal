#include "button_gaps.h"

#include "colour.h"
#include "dom.h"
#include "geometry.h"
#include "grid.h"
#include "hidden.h"
#include "text.h"

#include <algorithm>
#include <climits>
#include <cstdint>
#include <iterator>
#include <map>
#include <set>
#include <string>
#include <utility>

using namespace litehtml;

namespace cg
{
namespace
{
enum class Side : std::uint8_t
{
    over,
    under
};

const Box NOWHERE{INT_MAX, INT_MIN, INT_MAX, INT_MIN};

bool any(const Box& box) { return box.r0 <= box.r1; }

element::ptr link_in(const element::ptr& el)
{
    if(tag_is(el, "a")) return el;
    for(auto& child : el->children())
        if(element::ptr link = link_in(child)) return link;
    return nullptr;
}

std::string href_of(const element::ptr& link)
{
    const char* href = link ? link->get_attr("href") : nullptr;
    return href ? href : "";
}

// The nearest box round `el` with a fill has this one.
bool on_fill(const element::ptr& el, uint32_t fill)
{
    for(auto box = el; box; box = box->parent())
        if(web_color own = fill_of(box); own.alpha) return rgb(own) == fill;
    return false;
}

bool within(element::ptr el, const element* box)
{
    while(el && el.get() != box) el = el->parent();
    return el != nullptr;
}

bool flex(const element::ptr& el)
{
    style_display d = el->css().get_display();
    return d == display_flex || d == display_inline_flex;
}

// All the children of `parent` stand side by side. Flex items that wrap may not.
bool in_a_row(const element::ptr& parent)
{
    const css_properties& css = parent->css();
    bool across =
        css.get_flex_direction() == flex_direction_row || css.get_flex_direction() == flex_direction_row_reverse;
    bool one_line = flex(parent) && across && css.get_flex_wrap() == flex_wrap_nowrap;
    return css.get_display() == display_table_row || one_line;
}

css_length& of(css_margins& m, Side side) { return side == Side::over ? m.top : m.bottom; }

// A cell takes no margin; the fill its padding adds is cut by `shape_buttons`.
void add_row(const element::ptr& el, Side side)
{
    css_properties& css = el->css();
    if(css.get_display() == display_table_row)
    {
        for(auto& cell : cells_of(el)) add_row(cell, side);
        return;
    }

    bool cell = css.get_display() == display_table_cell;
    if(css.get_display() == display_inline) css.set_display(display_inline_block);
    css_margins m = cell ? css.get_padding() : css.get_margins();
    css_length& room = of(m, side);
    room.set_value(px_or(room, 0) + CH, css_units_px);
    if(cell) css.set_padding(m);
    else css.set_margins(m);
}

class Parting
{
  public:
    bool changed = false;

    Parting(const element::ptr& root, const std::vector<Button>& buttons)
    {
        for(auto& button : buttons) shells.insert(button.shell.get());
        gather(root, false);
    }

    void part(const Button& button, Side side)
    {
        const element::ptr& shell = button.shell;
        const Box own = where(shell);
        // An inline label on two rows is part of its paragraph's lines.
        bool wrapped = shell->css().get_display() == display_inline && own.r0 != own.r1;
        const int edge = side == Side::over ? own.r0 : own.r1;
        const auto beyond = leaves.find(side == Side::over ? edge - 1 : edge + 1);
        if(!any(own) || wrapped || beyond == leaves.end()) return;

        // The boxes that move down together: the button, or its whole row.
        std::vector<element::ptr> moved{shell};
        // Words the mail did not break off are lines of one paragraph.
        bool broken = false;
        for(element::ptr el = shell; el->parent(); el = el->parent())
        {
            const Beside beside = look(el, side, edge, broken);
            const element* self = el.get();
            if(beside.touching && foreign(button, beside.touching, beyond->second) &&
               parted.insert(std::minmax(self, beside.touching)).second)
            {
                for(auto& box : moved) add_row(box, side);
                changed = true;
            }

            if(beside.touching || beside.ends) return;
            if(!beside.level.empty())
            {
                moved = beside.level;
                moved.push_back(el);
            }
        }
    }

  private:
    struct Leaf
    {
        element::ptr el;
        Box box;
        bool of_button;
    };

    struct Beside
    {
        // What stands on the row right over or under.
        const element* touching = nullptr;
        // Something other than words to part lies there.
        bool ends = false;
        // The boxes side by side with it.
        std::vector<element::ptr> level;
    };

    Box gather(const element::ptr& el, bool of_button)
    {
        Box out = NOWHERE;
        if(unseen(el)) return out;
        of_button = of_button || shells.count(el.get());
        if(el->is_text() || el->is_replaced()) out = leaf(el, of_button);
        else
            for(auto& child : el->children())
            {
                const Box in = gather(child, of_button);
                if(!any(in)) continue;
                out = {std::min(out.r0, in.r0), std::max(out.r1, in.r1), std::min(out.c0, in.c0),
                       std::max(out.c1, in.c1)};
            }

        return shown[el.get()] = out;
    }

    [[nodiscard]] Box where(const element::ptr& el) const
    {
        const auto it = shown.find(el.get());
        return it == shown.end() ? NOWHERE : it->second;
    }

    Box leaf(const element::ptr& el, bool of_button)
    {
        std::string text;
        if(el->is_text()) el->get_text(text);
        if((el->is_text() && squeezed(text).empty()) || !el->get_render_item()) return NOWHERE;
        const Box box = cells_of(el->get_placement());
        if(box.r0 > box.r1 || box.c0 > box.c1) return NOWHERE;
        for(int r : {box.r0, box.r1}) leaves[r].push_back({el, box, of_button});
        return box;
    }

    // `box` has words in `row` that are not the button's own. The next line
    // of a card is: words in its fill, or a cell of its link.
    [[nodiscard]] static bool foreign(const Button& button, const element* box, const std::vector<Leaf>& row)
    {
        element::ptr link = link_in(button.el);
        if(!link) link = link_of(button.el);
        const std::string href = href_of(link);
        const uint32_t fill = rgb(fill_of(button.shell));
        const bool cell = button.shell->css().get_display() == display_table_cell;
        return std::any_of(row.begin(), row.end(), [&](const Leaf& other) {
            if(!within(other.el, box)) return false;
            if(!other.of_button) return !on_fill(other.el, fill);
            return !cell || href.empty() || href_of(link_of(other.el)) != href;
        });
    }

    Beside look(const element::ptr& el, Side side, int edge, bool& broken)
    {
        Beside beside;
        const element::ptr parent = el->parent();
        std::vector<element::ptr> all(parent->children().begin(), parent->children().end());
        if(side == Side::over) std::reverse(all.begin(), all.end());
        const bool row = in_a_row(parent);
        const bool items = flex(parent);
        broken = broken || items || !(in_line(el) || el->css().get_display() == display_inline_block);
        bool past = false;
        for(auto& other : all)
        {
            if(other == el)
            {
                past = true;
                continue;
            }

            const Box box = where(other);
            if(past && tag_is(other, "br")) broken = true;
            if(!any(box)) continue;
            const int near = side == Side::over ? box.r1 : box.r0;
            const int far = side == Side::over ? box.r0 : box.r1;
            const int step = side == Side::over ? -1 : 1;
            if(row || (box.r0 <= edge && box.r1 >= edge))
            {
                // Its own rows go on past the button's: nothing lies right there.
                if((far - edge) * step > 0) beside.ends = true;
                if(items || !in_line(other)) beside.level.push_back(other);
                continue;
            }

            if(!past) continue;
            if(near == edge + step && (broken || !in_line(other))) beside.touching = other.get();
            else beside.ends = true;
            return beside;
        }

        return beside;
    }

    std::set<const element*> shells;
    std::map<const element*, Box> shown;
    // By row; a word stands on one, an image's label may take several.
    std::map<int, std::vector<Leaf>> leaves;
    std::set<std::pair<const element*, const element*>> parted;
};
} // namespace

bool part_buttons(const element::ptr& root, const std::vector<Button>& buttons)
{
    if(buttons.empty()) return false;
    Parting parting(root, buttons);
    for(auto& button : buttons)
    {
        // No room of theirs went, so none is kept.
        if(button.marked_words) continue;
        parting.part(button, Side::over);
        parting.part(button, Side::under);
    }

    return parting.changed;
}
} // namespace cg
