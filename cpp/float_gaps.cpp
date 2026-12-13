#include "float_gaps.h"

#include "dom.h"
#include "geometry.h"

using namespace litehtml;

namespace cg
{
namespace
{
// A float of set width is a column of the mail's layout, sized to fit its
// row with the others: a margin more would push the last one under.
bool as_wide_as_its_words(const css_properties& css)
{
    return css.get_float() != float_none && css.get_width().is_predefined();
}

// Words in the flow of the float's own box, which run past its side.
bool beside_text(const element::ptr& el)
{
    element::ptr box = el->parent();
    if(!box) return false;
    for(auto& other : box->children())
        if(other != el && other->css().get_float() == float_none && worded(other)) return true;
    return false;
}
} // namespace

void gap_floats(const element::ptr& root)
{
    css_properties& css = root->css();
    if(as_wide_as_its_words(css) && worded(root) && beside_text(root))
    {
        // The side text flows past, and what sets the words off it already.
        bool right = css.get_float() == float_right;
        css_margins m = css.get_margins();
        css_length& margin = right ? m.left : m.right;
        const css_length& padding = right ? css.get_padding().left : css.get_padding().right;
        const css_border& border = right ? css.get_borders().left : css.get_borders().right;
        if(px_or(margin, 0) + px_or(padding, 0) + px_or(border.width, 0) < CW)
        {
            margin.set_value(CW, css_units_px);
            css.set_margins(m);
        }
    }

    for(auto& child : root->children()) gap_floats(child);
}
} // namespace cg
