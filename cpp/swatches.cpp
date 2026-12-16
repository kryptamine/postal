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
const float SWATCH_PX = 1.5F * CH;
const float SWATCH_COLS = 2;

// A ring or a box of a swatch's size, with no words, marks a step of a
// timeline: a cell thick, its border drew a frame two rows high round
// nothing. It is filled with its border's colour instead.
void fill_marker(const element::ptr& el)
{
    if(unseen(el) || !bare(el) || el->css().get_display() == display_inline) return;
    css_properties& css = el->css();
    const css_borders& b = css.get_borders();
    for(const css_border* e : {&b.top, &b.bottom, &b.left, &b.right})
        if(!shown(*e) || e->color.alpha == 0) return;
    float w = px_or(css.get_width(), 0), h = px_or(css.get_height(), 0);
    if(w < CW || h >= SWATCH_PX || std::fabs(w - h) > SQUARE_SLACK) return;
    background bg = css.get_bg();
    bg.m_color = b.top.color;
    css.set_bg(bg);
    css.set_borders(css_borders());
}

void square(const element::ptr& el, std::vector<element::ptr>& swatches)
{
    fill_marker(el);
    if(swatch(el))
    {
        el->css().set_width(css_length(SWATCH_COLS * CW, css_units_px));
        el->css().set_height(css_length(CH, css_units_px));
        swatches.push_back(el);
        return;
    }

    for(auto& child : el->children()) square(child, swatches);
}
} // namespace

bool swatch(const element::ptr& el)
{
    if(unseen(el) || !filled(el) || !bare(el)) return false;
    const css_properties& css = el->css();
    // An inline box takes no width: its px say nothing of what it shows.
    if(css.get_display() == display_inline) return false;
    float w = px_or(css.get_width(), 0), h = px_or(css.get_height(), 0);
    return w >= CW && h < SWATCH_PX && std::fabs(w - h) <= SQUARE_SLACK;
}

bool shows_swatch(const element::ptr& el)
{
    if(unseen(el)) return false;
    return swatch(el) || std::any_of(el->children().begin(), el->children().end(), shows_swatch);
}

std::vector<element::ptr> square_swatches(const element::ptr& root)
{
    std::vector<element::ptr> swatches;
    square(root, swatches);
    return swatches;
}
} // namespace cg
