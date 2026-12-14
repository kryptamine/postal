#include "swatches.h"

#include "dom.h"
#include "geometry.h"
#include "hidden.h"

#include <algorithm>
#include <cmath>

using namespace litehtml;

namespace cg
{
namespace
{
// The px two sides may differ by and still read as a square.
const float SQUARE_SLACK = 2;
// A row and a half: a higher square falls on cells as one by its px alone.
const float SWATCH_PX = 24;
} // namespace

bool swatch(const element::ptr& el)
{
    if(el->is_text() || el->is_comment() || unseen(el) || !filled(el) || worded(el)) return false;
    for(auto& child : el->children())
        if(!child->is_text() && !child->is_comment()) return false;
    const css_properties& css = el->css();
    if(css.get_display() == display_inline) return false;
    float w = px_or(css.get_width(), 0), h = px_or(css.get_height(), 0);
    return w >= CW && h < SWATCH_PX && std::fabs(w - h) <= SQUARE_SLACK;
}

bool shows_swatch(const element::ptr& el)
{
    if(el->is_comment() || unseen(el)) return false;
    if(swatch(el)) return true;
    return std::any_of(el->children().begin(), el->children().end(), shows_swatch);
}

void square_swatches(const element::ptr& root)
{
    if(swatch(root))
    {
        // A row high as well, so it is a swatch still to the passes after.
        root->css().set_width(css_length(2 * CW, css_units_px));
        root->css().set_height(css_length(CH, css_units_px));
        return;
    }

    for(auto& child : root->children()) square_swatches(child);
}
} // namespace cg
