#include "badges.h"

#include "colour.h"
#include "dom.h"

#include <limits>

using namespace litehtml;

namespace cg
{
namespace
{
// A step's number, a tick, an initial: a word longer is a label.
const int MARK_CELLS = 3;
// Twice a 24 px badge: a box wider is a cell or a section.
const float BADGE_PX = 48;

bool small(const css_length& l) { return px_or(l, std::numeric_limits<float>::infinity()) <= BADGE_PX; }

// The innermost fill round a short mark; a link's fill is a button, kept.
bool badge(const element::ptr& el, const Holds& h)
{
    if(!filled(el) || tag_is(el, "a") || link_of(el)) return false;
    if(h.over || h.linked || h.filled || h.labelled || h.blocks || h.words().empty()) return false;
    return h.length <= MARK_CELLS && small(el->css().get_width());
}

// The styles are computed, so each word holds its own copy of the colour.
// White on the fill would vanish on a light page: the fill inks it instead.
void unfill(const element::ptr& el, const web_color& fill)
{
    css_properties& css = el->css();
    if(page_light(rgb(css.get_color()))) css.set_color(fill);
    background bg = css.get_bg();
    bg.m_color = web_color::transparent;
    css.set_bg(bg);
    for(auto& child : el->children()) unfill(child, fill);
}
} // namespace

void unfill_badges(const element::ptr& root, const Contents& contents)
{
    if(root->is_text() || root->is_comment()) return;
    if(badge(root, contents.of(root.get())))
    {
        // A copy: `unfill` clears the fill it is read from.
        const web_color fill = fill_of(root);
        return unfill(root, fill);
    }

    for(auto& child : root->children()) unfill_badges(child, contents);
}
} // namespace cg
