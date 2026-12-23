#include "form_controls.h"

#include "dom.h"
#include "geometry.h"

using namespace litehtml;

namespace cg
{
namespace
{
const int LIST_ROWS = 8, BORDER_ROWS = 2;
} // namespace

void limit_controls(const element::ptr& root)
{
    css_properties& css = root->css();
    if(tag_is(root, "select")) css.set_max_height(css_length(float(LIST_ROWS + BORDER_ROWS) * CH, css_units_px));
    if(tag_is(root, "input"))
    {
        css.set_box_sizing(box_sizing_border_box);
        css.set_max_width(css_length(100, css_units_percentage));
    }

    if(tag_is(root, "textarea"))
    {
        css.set_width(css_length::predef_value(sizing_auto));
        css.set_height(css_length::predef_value(sizing_auto));
        css.set_min_height(css_length(0, css_units_px));
    }

    for(auto& child : root->children()) limit_controls(child);
}
} // namespace cg
