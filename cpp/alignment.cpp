#include "alignment.h"

#include "dom.h"
#include "hidden.h"
#include "text.h"

#include <algorithm>
#include <cctype>
#include <set>
#include <string>
#include <vector>

using namespace litehtml;

namespace cg
{
namespace
{
const size_t PARAGRAPH_LINES = 3;

bool in_flow(const element::ptr& el)
{
    style_display d = el->css().get_display();
    return d == display_inline || d == display_inline_text;
}

// The rows the words `el` lays out itself stand on, and the breaks it
// forces between them: those of its inline children, not of blocks in it.
void lines(const element::ptr& el, std::set<float>& rows, size_t& breaks)
{
    for(auto& child : el->children())
    {
        if(child->is_comment() || child->css().get_display() == display_none) continue;
        if(tag_is(child, "br")) breaks++;
        else if(child->is_text() && !child->is_space() && child->get_render_item())
        {
            position p = child->get_placement();
            if(float(p.height) > 0) rows.insert(float(p.y));
        }
        else if(in_flow(child)) lines(child, rows, breaks);
    }
}

// A table row of two cells whose first shows one glyph that is no letter
// or digit, a bullet, is a list item built of cells.
bool bulleted(const element::ptr& row)
{
    if(!tag_is(row, "tr")) return false;
    std::vector<element::ptr> cells_in;
    for(auto& cell : row->children())
        if(cell->css().get_display() == display_table_cell) cells_in.push_back(cell);
    if(cells_in.size() != 2) return false;
    std::string text;
    shown_text(cells_in[0], text);
    text = squeezed(text);
    return cells(text.c_str()) == 1 && !std::isalnum(static_cast<unsigned char>(text[0]));
}

void spread(const element::ptr& el, bool listed)
{
    css_properties& css = el->css();
    listed = listed || css.get_display() == display_list_item || bulleted(el);
    if(css.get_text_align() == text_align_justify || (listed && css.get_text_align() == text_align_center))
        css.set_text_align(text_align_left);
    for(auto& child : el->children()) spread(child, listed);
}
bool set_right(const css_properties& css)
{
    // Of both `right` and the `-webkit-right` of an `align` attribute.
    return css.get_text_align() == text_align_right;
}

// Hebrew and Arabic letters: text of a script that starts at the right.
bool starts_right(const element::ptr& el)
{
    std::string text;
    shown_text(el, text);
    for(size_t i = 0; i + 1 < text.size(); i++)
    {
        auto lead = static_cast<unsigned char>(text[i]);
        if(lead >= 0xD6 && lead <= 0xDF) return true;
    }

    return false;
}

bool shows(const element::ptr& el, const Contents& contents)
{
    return !unseen(el) && !contents.of(el.get()).shows_nothing();
}

// The last words `el` shows are set right, as a column of prices is.
bool ends_right(const element::ptr& el, const Contents& contents)
{
    element::ptr last = el, block = el;
    while(last)
    {
        if(!last->is_text() && !in_flow(last)) block = last;
        const auto& in = last->children();
        auto child = std::find_if(in.rbegin(), in.rend(), [&](auto& c) { return shows(c, contents); });
        last = child == in.rend() ? nullptr : *child;
    }

    return set_right(block->css());
}

bool pictured(const element::ptr& el)
{
    const auto& in = el->children();
    return tag_is(el, "img") || std::any_of(in.begin(), in.end(), pictured);
}

// Whether `el` shares its row with another of `shown`, the children of its
// box that show something. `floated`: a float stands before it.
bool beside(const element::ptr& el, const std::vector<element::ptr>& shown, bool floated)
{
    if(shown.size() < 2) return false;
    style_display box = el->parent()->css().get_display();
    if(box == display_flex || box == display_inline_flex) return true;
    if(floated && el->css().get_clear() == clear_none) return true;
    return el->css().get_display() == display_table_cell || el->is_inline_box() || el->is_float();
}

void lone(const element::ptr& el, const Contents& contents)
{
    if(set_right(el->css()) && !in_flow(el) && !starts_right(el)) el->css().set_text_align(text_align_left);
    std::vector<element::ptr> shown;
    for(auto& child : el->children())
        if(shows(child, contents)) shown.push_back(child);

    // `under`: the words right above are set right.
    bool floated = false, under = false;
    for(auto& child : shown)
    {
        // A total stands under its column of prices; a card has a picture.
        bool total = under && !pictured(child);
        if(!child->is_text() && !total && !beside(child, shown, floated)) lone(child, contents);
        floated = floated || child->is_float();
        under = ends_right(child, contents) && !starts_right(child);
    }
}
} // namespace

void left_align_lone(const element::ptr& root, const Contents& contents) { lone(root, contents); }

void left_align_spread(const element::ptr& root) { spread(root, false); }

void align_blocks(const element::ptr& el)
{
    if(el->css().get_specified_text_align() == text_align_webkit_center)
        for(auto& child : el->children())
        {
            css_properties& css = child->css();
            css_margins m = css.get_margins();
            // A block of auto width fills its container: nothing to centre.
            bool narrow = css.get_display() == display_table ||
                          (css.get_display() == display_block &&
                           (!css.get_width().is_auto_or_none() || !css.get_max_width().is_auto_or_none()));
            if(!narrow || css.get_float() != float_none || m.left.is_predefined() || m.right.is_predefined()) continue;
            m.left = m.right = css_length::predef_value(0);
            css.set_margins(m);
        }

    for(auto& child : el->children()) align_blocks(child);
}

bool left_align_paragraphs(const element::ptr& root)
{
    if(root->is_comment() || root->is_text() || root->css().get_display() == display_none) return false;
    bool changed = false;
    if(root->css().get_text_align() == text_align_center && !in_flow(root))
    {
        std::set<float> rows;
        size_t breaks = 0;
        lines(root, rows, breaks);
        // Lines the mail broke itself are a list, an address: not wrapped.
        if(rows.size() >= PARAGRAPH_LINES + breaks)
        {
            root->css().set_text_align(text_align_left);
            changed = true;
        }
    }
    for(auto& child : root->children()) changed = left_align_paragraphs(child) || changed;
    return changed;
}
} // namespace cg
