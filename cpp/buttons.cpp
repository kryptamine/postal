#include "buttons.h"

#include "collapse.h"
#include "colour.h"
#include "dom.h"

#include <algorithm>
#include <cstdint>

using namespace litehtml;

namespace cg
{
namespace
{
// The cells of a button's fill at each side of its label.
const int BUTTON_PAD = 2;

// One line of a few words, all a link's, in no filled box further in.
bool label(const element::ptr& el, const Holds& h)
{
    if(h.over || h.words().empty() || h.blocks || h.filled) return false;
    return tag_is(el, "a") || link_of(el) || h.linked;
}

// A box that held a picture wider than an icon, gone now, is a band round
// a logo: its one line of words left, a link, made it a button.
bool held_picture(const element::ptr& el)
{
    if(tag_is(el, "img")) return el->css().get_display() == display_none && px_or(el->css().get_width(), 0) > ICON_PX;
    return std::any_of(el->children().begin(), el->children().end(), held_picture);
}

int cells_in(const element::ptr& el)
{
    int count = el->css().get_display() == display_table_cell;
    for(auto& child : el->children()) count += cells_in(child);
    return count;
}

// A cell under `el` other than `cell` has a border on every side: a grid of data.
bool boxed_cell(const element::ptr& el, const element::ptr& cell)
{
    if(el != cell && el->css().get_display() == display_table_cell && boxed(el)) return true;
    return std::any_of(el->children().begin(), el->children().end(),
                       [&](const element::ptr& child) { return boxed_cell(child, cell); });
}

// A box with a border on every side and no fill of its own round a label.
// A cell of a table with other cells is a cell of data that holds a link,
// unless it has its row to itself and no other cell is ruled: a card's
// outlined button under its text.
bool outlined(const element::ptr& el)
{
    if(!boxed(el)) return false;
    if(el->css().get_display() != display_table_cell) return true;
    auto table = table_of(el);
    if(!table) return false;
    if(cells_in(table) == 1) return true;
    return cells_of(el->parent()).size() == 1 && !boxed_cell(table, el);
}

// The border's colour, or the label's where the border is too light to
// stand as a fill on a page.
void fill_from_border(const element::ptr& el)
{
    css_properties& css = el->css();
    web_color fill = css.get_borders().top.color;
    if(page_light(rgb(fill))) fill = css.get_color();
    if(page_light(rgb(fill))) fill = web_color(128, 128, 128);
    background bg = css.get_bg();
    bg.m_color = fill;
    css.set_bg(bg);
}

// A page-light fill further in lay over the fill the box took from its
// border, and the label stood on the page again.
void clear_light_fills(const element::ptr& el)
{
    for(auto& child : el->children())
    {
        if(child->is_text() || child->is_comment()) continue;
        if(background bg = child->css().get_bg(); bg.m_color.alpha && !filled(child))
        {
            bg.m_color = web_color::transparent;
            child->css().set_bg(bg);
        }

        clear_light_fills(child);
    }
}

// A row or block in a button that shows nothing, a space even, pads it:
// a row of `&nbsp;` in the label's font stood as a row of fill.
void drop_spacers(const element::ptr& el, const Contents& contents)
{
    for(auto& child : el->children())
    {
        style_display display = child->css().get_display();
        bool box = display == display_table_row || display == display_block;
        if(box && contents.of(child.get()).shows_nothing()) child->css().set_display(display_none);
        else drop_spacers(child, contents);
    }
}

// The boxes round `button` in its own fill that show nothing else are its
// shape too: a cell or table of `height: 50px` stood as a slab round the label.
void collapse_shell(const element::ptr& button, const Contents& contents)
{
    // A page-light button gives way to the terminal: its frame is its shape.
    if(!filled(button)) return;
    const web_color& fill = button->css().get_bg().m_color;
    const std::string label = contents.of(button.get()).words();
    for(auto box = button->parent(); box; box = box->parent())
    {
        const web_color& bg = box->css().get_bg().m_color;
        bool shell = (!bg.alpha || rgb(bg) == rgb(fill)) && contents.of(box.get()).words() == label;
        if(!shell) return;
        if(bg.alpha) collapse(box);
        else
        {
            box->css().set_height(css_length::predef_value(sizing_auto));
            box->css().set_min_height(css_length(0, css_units_px));
        }
    }
}

// `el` lies on a section of its own colour, which shows more than `el` does:
// its fill shows nowhere.
bool blends(const element::ptr& el, const Contents& contents)
{
    for(auto box = el->parent(); box; box = box->parent())
    {
        const web_color& bg = box->css().get_bg().m_color;
        if(!bg.alpha) continue;
        if(rgb(bg) != rgb(fill_of(el))) return false;
        if(contents.of(box.get()).words() != contents.of(el.get()).words()) return true;
    }
    return false;
}

// The innermost filled box round a label is a button; the sections round
// it are not. A page-light fill gives way to the terminal's.
void flatten(const element::ptr& el, const Contents& contents, std::vector<element::ptr>& out)
{
    // A word has no box of its own, and litehtml leaves its styles unset.
    if(el->is_text() || el->is_comment()) return;
    bool own_fill = filled(el) && !blends(el, contents);
    if(label(el, contents.of(el.get())) && (own_fill || outlined(el)) && !held_picture(el))
    {
        if(!own_fill)
        {
            fill_from_border(el);
            clear_light_fills(el);
        }

        // A slab three rows high reads as no button, and a border a cell
        // thick only adds a row to the fill that is its shape.
        collapse(el);
        drop_spacers(el, contents);
        collapse_shell(el, contents);
        out.push_back(el);
        return;
    }
    for(auto& child : el->children()) flatten(child, contents, out);
}

// The cell shows `fill` and nothing else, and no row over or under the
// button carries the fill on: that would be a section it lies in.
bool fill_only(Grid& grid, const Box& button, int r, int c, uint32_t fill)
{
    auto carries = [&](int row) {
        return row >= 0 && row < grid.rows() && (grid.at(row, c)->bg & ~CG_BG_PANEL) == fill;
    };
    return fill && carries(r) && grid.at(r, c)->flags == 0 && !carries(button.r0 - 1) && !carries(button.r1 + 1);
}

// The cells the words of `button` stand in: an inline one has no box of
// its own to ask for. Empty when it shows none.
Box words_of(const element::ptr& button, Grid& grid)
{
    std::vector<position> words;
    leaf_boxes(button, words);
    Box box{INT32_MAX, -1, INT32_MAX, -1};
    for(auto& p : words)
    {
        Box word = cells_of(p);
        box = {std::min(box.r0, word.r0), std::max(box.r1, word.r1), std::min(box.c0, word.c0),
               std::max(box.c1, word.c1)};
    }
    return {std::max(box.r0, 0), std::min(box.r1, grid.rows() - 1), std::max(box.c0, 0),
            std::min(box.c1, grid.cols - 1)};
}

// `box` holds the button's words; the fill round them is cut back or let
// out to BUTTON_PAD cells past the first and the last glyph of any row.
void shape(Grid& grid, const Box& box)
{
    int first = INT32_MAX, last = -1;
    for(int r = box.r0; r <= box.r1; r++)
        for(int c = box.c0; c <= box.c1; c++)
            if(cg_cell& cell = *grid.at(r, c); (cell.flags & CG_TEXT) && !is(cell, " "))
            {
                first = std::min(first, c);
                last = std::max(last, c);
            }
    if(last < 0) return;
    int from = first - BUTTON_PAD, to = last + BUTTON_PAD, end = grid.cols - 1;
    for(int r = box.r0; r <= box.r1; r++)
    {
        uint32_t fill = 0;
        for(int c = box.c0; c <= box.c1 && !fill; c++)
            if(grid.at(r, c)->flags & CG_TEXT) fill = grid.at(r, c)->bg & ~CG_BG_PANEL;
        // A box round the button in its own fill is part of its shape.
        int c0 = box.c0, c1 = box.c1;
        while(c0 > 0 && fill_only(grid, box, r, c0 - 1, fill)) c0--;
        while(c1 < end && fill_only(grid, box, r, c1 + 1, fill)) c1++;
        uint32_t left = c0 > 0 ? grid.at(r, c0 - 1)->bg : 0;
        uint32_t right = c1 < end ? grid.at(r, c1 + 1)->bg : 0;
        for(int c = std::max(std::min(c0, from), 0); c <= std::min(std::max(c1, to), end); c++)
        {
            cg_cell& cell = *grid.at(r, c);
            if(c < from) cell.bg = left;
            else if(c > to) cell.bg = right;
            // The fill takes its box, and outside it only cells that show nothing.
            else if((c >= c0 && c <= c1) || (cell.flags == 0 && is(cell, " "))) cell.bg = fill;
            // The fill says it can be pressed; a link's underline is noise.
            if(cell.flags & CG_TEXT) cell.flags = (cell.flags | CG_BOLD) & ~uint32_t(CG_UNDERLINE);
        }
        bool pill = box.r0 == box.r1 && (fill & CG_BG_ROUND);
        if(pill && from >= 0 && grid.at(r, from)->flags == 0) grid.at(r, from)->flags = CG_CAP_LEFT;
        if(pill && to <= end && grid.at(r, to)->flags == 0) grid.at(r, to)->flags = CG_CAP_RIGHT;
    }
}
} // namespace

void shape_buttons(const std::vector<element::ptr>& buttons, Grid& grid)
{
    for(auto& button : buttons) shape(grid, words_of(button, grid));
}

std::vector<element::ptr> flatten_buttons(const element::ptr& root, const Contents& contents)
{
    std::vector<element::ptr> buttons;
    flatten(root, contents, buttons);
    return buttons;
}
} // namespace cg
