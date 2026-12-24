#include "fluid_rows.h"

#include "dom.h"
#include "fluid_columns.h"
#include "geometry.h"
#include "hidden.h"
#include "text.h"

#include <litehtml/el_text.h>

#include <algorithm>
#include <sstream>
#include <string>
#include <utility>

using namespace litehtml;

namespace cg
{
namespace
{
// The px between the content of two columns side by side.
float between(const css_properties& l, const css_properties& r)
{
    const css_border &lb = l.get_borders().right, &rb = r.get_borders().left;
    return px_or(l.get_padding().right, 0) + px_or(l.get_margins().right, 0) + (shown(lb) ? CW : 0) +
           px_or(r.get_padding().left, 0) + px_or(r.get_margins().left, 0) + (shown(rb) ? CW : 0);
}

// A column of padding at the right of `css`, out of its own width. False
// for a share of the row with padding outside it, which has no such width.
bool pad_inside(css_properties& css)
{
    css_length width = css.get_width();
    bool border_box = css.get_box_sizing() == box_sizing_border_box;
    if(!border_box && !in_px(width) && inner_sides(css) > 0) return false;
    if(!border_box && in_px(width))
    {
        if(width.val() < 2 * CW) return false;
        css.set_width(css_length(width.val() - CW, css_units_px));
    }

    if(!border_box && !in_px(width)) css.set_box_sizing(box_sizing_border_box);
    css_margins p = css.get_padding();
    p.right.set_value(CW, css_units_px);
    css.set_padding(p);
    return true;
}

// The spaces between the columns of `row`, each with the column before it.
std::vector<std::pair<element::ptr, size_t>> spaces_in(const element::ptr& box, const Row& row)
{
    std::vector<std::pair<element::ptr, size_t>> out;
    size_t before = 0;
    bool inside = false;
    for(auto& child : box->children())
    {
        if(child == row.front().el) inside = true;
        else if(inside && child == row[before + 1].el) before++;
        if(before + 1 == row.size()) break;
        if(inside && child->is_white_space() && !unseen(child)) out.emplace_back(child, before);
    }

    return out;
}

bool sized_in_px(const Column& c)
{
    const css_properties& css = c.el->css();
    return in_px(css.get_width()) || in_px(css.get_max_width());
}

// A word wider than its column spills over the next one, or past the row.
bool holds_its_words(const Column& c)
{
    std::string text;
    shown_text(c.el, text);
    std::istringstream words(text);
    float longest = 0;
    for(std::string word; words >> word;) longest = std::max(longest, float(cells(word.c_str())) * CW);
    return longest + inner_sides(c.el->css()) <= c.outer;
}

void close_spaces(const element::ptr& box, const Row& row, float room)
{
    auto spaces = spaces_in(box, row);
    float taken = width_of(row);
    // Shares of a row that add up to it wrap in a browser over the spaces.
    if(!std::all_of(row.begin(), row.end(), sized_in_px))
        for(auto& [space, before] : spaces) taken += float(space->css().get_font_size()) / 4;
    if(taken > room + 1 || !std::all_of(row.begin(), row.end(), holds_its_words)) return;

    for(auto& [space, before] : spaces)
    {
        css_properties& left = row[before].el->css();
        if(between(left, row[before + 1].el->css()) < CW && !pad_inside(left)) continue;
        // Not hidden: it shares its styles with every word of its box.
        if(auto text = std::dynamic_pointer_cast<el_text>(space)) text->set_text("");
    }
}

void narrow(css_properties& css, float by)
{
    css_length width = css.get_width(), most = css.get_max_width();
    if(in_px(width) && width.val() > by) css.set_width(css_length(width.val() - by, css_units_px));
    if(in_px(most) && most.val() > by) css.set_max_width(css_length(most.val() - by, css_units_px));
}
} // namespace

FluidRows::FluidRows(const element::ptr& root, float pane) { collect(root, pane, pane); }

void FluidRows::collect(const element::ptr& box, float around, float pane)
{
    if(unseen(box) || box->is_text()) return;
    float room = std::min(room_in(box, around), pane);
    for(auto& row : rows_in(box, room))
    {
        if(row.size() < 2) continue;
        if(std::all_of(row.begin(), row.end(), sized_in_px))
        {
            std::vector<element::ptr> columns;
            columns.reserve(row.size());
            for(auto& c : row) columns.push_back(c.el);
            rows[box.get()].push_back(std::move(columns));
        }

        if(!row.front().floated) close_spaces(box, row, room);
    }

    for(auto& child : box->children()) collect(child, room, pane);
}

void FluidRows::fit_in_cells(const element::ptr& root, float pane) const { fit(root, pane, pane); }

void FluidRows::fit(const element::ptr& box, float around, float pane) const
{
    if(unseen(box) || box->is_text()) return;
    float room = std::min(room_in(box, around), pane);
    if(auto found = rows.find(box.get()); found != rows.end())
        for(auto& row : found->second)
        {
            float taken = 0;
            for(auto& el : row)
                if(auto c = column(el, room)) taken += c->outer;
            if(taken > room) narrow(row.back()->css(), taken - room);
        }

    for(auto& child : box->children()) fit(child, room, pane);
}
} // namespace cg
