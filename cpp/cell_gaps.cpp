#include "cell_gaps.h"

#include "dom.h"
#include "geometry.h"
#include "superscripts.h"
#include "swatches.h"

using namespace litehtml;

namespace cg
{
namespace
{
bool cell(const element::ptr& el) { return el->css().get_display() == display_table_cell; }

// A length in px; one in another unit, a share or an em, sets the cells
// apart as far as a column does.
float px(const css_length& l) { return px_or(l, l.val() == 0 ? 0 : CW); }

// The px between two cells side by side: padding, borders and spacing.
float between(const element::ptr& left, const element::ptr& right)
{
    const css_properties &l = left->css(), &r = right->css();
    float gap = px(l.get_padding().right) + px(r.get_padding().left) + px(l.get_borders().right.width) +
                px(r.get_borders().left.width);
    if(element::ptr table = table_of(left)) gap += px(table->css().get_border_spacing_x());
    return gap;
}

// Words beside words or a swatch. Two swatches side by side are one bar.
bool touching(const element::ptr& left, const element::ptr& right)
{
    bool l = worded(left), r = worded(right);
    return (l && (r || shows_swatch(right))) || (r && shows_swatch(left));
}

// A whole column: less would snap away with the padding. It comes out of a
// width in px, which leaves room for it: a cell's width is its content's.
void pad(const element::ptr& cell, css_length css_margins::* side)
{
    css_properties& css = cell->css();
    css_margins p = css.get_padding();
    (p.*side).set_value(CW, css_units_px);
    css.set_padding(p);
    if(css.get_box_sizing() == box_sizing_border_box) return;
    if(float width = px_or(css.get_width(), 0); width >= 2 * CW) css.set_width(css_length(width - CW, css_units_px));
}
} // namespace

void gap_cells(const element::ptr& root)
{
    element::ptr before;
    for(auto& child : root->children())
    {
        if(child->is_comment() || child->css().get_display() == display_none) continue;
        if(cell(child))
        {
            // Raised digits stay on the words before them: cents on a price.
            if(before && touching(before, child) && !raised(child) && between(before, child) < CW)
            {
                // A cell that is the swatch would fill its own padding.
                if(swatch(before)) pad(child, &css_margins::left);
                else pad(before, &css_margins::right);
            }

            before = child;
        }
        gap_cells(child);
    }
}
} // namespace cg
