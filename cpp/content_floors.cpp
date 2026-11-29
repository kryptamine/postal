#include "content_floors.h"

#include "dom.h"
#include "geometry.h"
#include "hidden.h"

#include <algorithm>
#include <litehtml/render_item.h>

using namespace litehtml;

namespace cg
{
namespace
{
bool in_px(const css_length& l) { return !l.is_predefined() && l.units() == css_units_px; }

// The least width of what `item` holds; an inline element such as a link
// counts none itself, its words do.
float held(render_item& item)
{
    float least = 0;
    for(auto& child : item.children())
    {
        bool inline_el = child->src_el()->css().get_display() == display_inline && !child->src_el()->is_text();
        least = std::max(least, inline_el ? held(*child) : float(child->get_intrinsic_min_size().width));
    }

    return least;
}

// A box with words stands right after `el`, on its line if it fits.
bool followed(const element::ptr& el)
{
    auto parent = el->parent();
    if(!parent) return false;
    const auto& siblings = parent->children();
    auto it = std::find(siblings.begin(), siblings.end(), el);
    for(++it; it != siblings.end(); ++it)
    {
        const element::ptr& next = *it;
        if(unseen(next) || next->is_white_space()) continue;
        return (next->is_inline_box() || next->is_float()) && worded(next);
    }

    return false;
}

// A cell is wider than a glyph of the font the mail chose, so a box sized
// to its words in px is a word short here, and that word spilt over the
// next box: `Справка и поддержк0+`.
bool widen(render_item& item)
{
    const element::ptr& el = item.src_el();
    css_properties& css = el->css();
    if(!(el->is_inline_box() || el->is_float()) || el->is_replaced() || !in_px(css.get_width()) || !followed(el))
        return false;
    // Its own least width is the width it fixes: what it holds asks more.
    float least = held(item);
    if(css.get_box_sizing() == box_sizing_border_box)
        least += float(item.get_paddings().width() + item.get_borders().width());
    if(least <= css.get_width().val()) return false;
    // The mail's font left room beside the words; a cell keeps them apart
    // from the next box's.
    least += CW;
    css.set_width(css_length(least, css_units_px));
    if(in_px(css.get_max_width()) && css.get_max_width().val() < least)
        css.set_max_width(css_length(least, css_units_px));
    return true;
}
} // namespace

bool widen_to_content(const std::shared_ptr<render_item>& root)
{
    if(!root) return false;
    bool grew = widen(*root);
    for(auto& child : root->children()) grew |= widen_to_content(child);
    return grew;
}
} // namespace cg
