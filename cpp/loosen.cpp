#include "loosen.h"

#include "dom.h"

#include <algorithm>

using namespace litehtml;

namespace cg
{
namespace
{
bool fixed(const css_length& l) { return !l.is_predefined() && l.units() != css_units_percentage; }
} // namespace

void loosen(const element::ptr& root, const std::vector<element::ptr>& swatches)
{
    css_properties& css = root->css();
    css.set_min_width(css_length(0, css_units_px));
    // An image's width is what its label is cut to, a swatch's all it shows.
    bool kept = tag_is(root, "img") || std::find(swatches.begin(), swatches.end(), root) != swatches.end();
    if(fixed(css.get_width()) && !kept) css.set_width(css_length::predef_value(sizing_auto));
    if(css.get_white_space() == white_space_nowrap) css.set_white_space(white_space_normal);
    if(css.get_white_space() == white_space_pre) css.set_white_space(white_space_pre_wrap);

    for(auto& child : root->children()) loosen(child, swatches);
}
} // namespace cg
