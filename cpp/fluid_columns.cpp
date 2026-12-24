#include "fluid_columns.h"

#include "dom.h"
#include "hidden.h"

#include <algorithm>

using namespace litehtml;

namespace cg
{
namespace
{
// `l` in px, a share of `of`; `none` when it is set in neither.
float resolved(const css_length& l, float of, float none)
{
    if(share(l)) return l.val() * of / 100;
    return px_or(l, none);
}

float sides(const css_margins& m) { return px_or(m.left, 0) + px_or(m.right, 0); }

// A link or a span set as an inline-block is a button or a badge in a line
// of words, unless it holds blocks.
bool holds_a_column(const element::ptr& el)
{
    if(!tag_is(el, "a") && !tag_is(el, "span")) return !el->is_replaced();
    const auto& in = el->children();
    return std::any_of(in.begin(), in.end(), [](const element::ptr& child) {
        return child->is_block_box() || child->css().get_display() == display_table;
    });
}
} // namespace

float inner_sides(const css_properties& css)
{
    const css_borders& b = css.get_borders();
    float borders = (shown(b.left) ? px_or(b.left.width, 0) : 0) + (shown(b.right) ? px_or(b.right.width, 0) : 0);
    return sides(css.get_padding()) + borders;
}

float room_in(const element::ptr& el, float around)
{
    const css_properties& css = el->css();
    float width = resolved(css.get_width(), around, around);
    if(float most = resolved(css.get_max_width(), around, 0); most > 0) width = std::min(width, most);
    // The spacing round a table's cells is inside its width.
    if(css.get_display() == display_table && css.get_border_collapse() == border_collapse_separate)
        width -= 2 * px_or(css.get_border_spacing_x(), 0);
    bool outer = css.get_box_sizing() == box_sizing_border_box || !in_px(css.get_width());
    return std::max(0.F, outer ? width - inner_sides(css) : width);
}

std::optional<Column> column(const element::ptr& el, float room)
{
    if(el->is_text() || cell_tag(el)) return std::nullopt;
    const css_properties& css = el->css();
    bool floated = css.get_float() != float_none;
    if(!(floated || css.get_display() == display_inline_block) || !holds_a_column(el)) return std::nullopt;
    float width = resolved(css.get_width(), room, 0);
    if(float most = resolved(css.get_max_width(), room, 0); most > 0) width = std::min(width, most);
    if(width <= 0) return std::nullopt;
    if(css.get_box_sizing() == box_sizing_content_box && in_px(css.get_width())) width += inner_sides(css);
    return Column{el, width + sides(css.get_margins()), floated};
}

std::vector<Row> runs_in(const element::ptr& box, float room)
{
    std::vector<Row> runs;
    bool open = false;
    for(auto& child : box->children())
    {
        if(unseen(child) || child->is_white_space()) continue;
        std::optional<Column> c = column(child, room);
        if(c && (!open || c->floated != runs.back().back().floated)) runs.emplace_back();
        if(c) runs.back().push_back(*c);
        open = c.has_value();
    }

    return runs;
}

std::vector<Row> rows_in(const element::ptr& box, float room)
{
    std::vector<Row> rows;
    for(auto& run : runs_in(box, room))
    {
        rows.emplace_back();
        float taken = 0;
        for(auto& c : run)
        {
            // Shares are rounded: three of 33.34% are one row.
            if(!rows.back().empty() && taken + c.outer > room + 1)
            {
                rows.emplace_back();
                taken = 0;
            }

            taken += c.outer;
            rows.back().push_back(c);
        }
    }

    return rows;
}

float width_of(const Row& row)
{
    float sum = 0;
    for(auto& c : row) sum += c.outer;
    return sum;
}
} // namespace cg
