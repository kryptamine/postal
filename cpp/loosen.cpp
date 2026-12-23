#include "loosen.h"

#include "dom.h"

#include <litehtml/el_text.h>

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
    // An image of no least width is as wide as its label: see `cut_labels`.
    bool image = tag_is(root, "img");
    css.set_min_width(image ? css_length::predef_value(0) : css_length(0, css_units_px));
    // An image's width is what its label is cut to, a swatch's all it shows.
    bool kept = image || std::find(swatches.begin(), swatches.end(), root) != swatches.end();
    if(fixed(css.get_width()) && !kept) css.set_width(css_length::predef_value(sizing_auto));
    if(css.get_white_space() == white_space_nowrap) css.set_white_space(white_space_normal);
    if(css.get_white_space() == white_space_pre) css.set_white_space(white_space_pre_wrap);

    // Words of adjacent spans, as in highlighted code, are one word to litehtml.
    if(auto text = std::dynamic_pointer_cast<el_text>(root)) text->allow_soft_wrap_before();

    for(auto& child : root->children()) loosen(child, swatches);
}

bool cut_labels(const element::ptr& root)
{
    bool any = tag_is(root, "img");
    if(any) root->css().set_min_width(css_length(0, css_units_px));
    for(auto& child : root->children()) any |= cut_labels(child);
    return any;
}
} // namespace cg
