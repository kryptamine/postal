#include "shared_rules.h"

#include "dom.h"
#include "hidden.h"

#include <algorithm>
#include <vector>

using namespace litehtml;

namespace cg
{
namespace
{
bool row(const element::ptr& el) { return el->css().get_display() == display_table_row; }

bool block(const element::ptr& el)
{
    style_display d = el->css().get_display();
    bool flow = d == display_block || d == display_table || d == display_list_item;
    return flow && el->css().get_float() == float_none;
}

// The boxes whose borders make an edge of `el`: its own, or for a row
// whose own does not show, those of every cell it shows.
std::vector<element::ptr> edge_owners(const element::ptr& el, bool bottom)
{
    const css_borders& b = el->css().get_borders();
    if(!row(el) || shown(bottom ? b.bottom : b.top)) return {el};
    std::vector<element::ptr> cells = cells_of(el);
    cells.erase(std::remove_if(cells.begin(), cells.end(), unseen), cells.end());
    return cells;
}

bool edge(const element::ptr& el, bool bottom)
{
    std::vector<element::ptr> owners = edge_owners(el, bottom);
    return !owners.empty() && std::all_of(owners.begin(), owners.end(), [bottom](const element::ptr& e) {
        const css_borders& b = e->css().get_borders();
        return shown(bottom ? b.bottom : b.top);
    });
}

// A row and its cells alike: a cell's own top would draw the rule again.
void drop_top(const element::ptr& el)
{
    std::vector<element::ptr> boxes = row(el) ? cells_of(el) : std::vector<element::ptr>{};
    boxes.push_back(el);
    for(auto& box : boxes)
    {
        css_borders b = box->css().get_borders();
        hide(b.top);
        box->css().set_borders(b);
    }
}

bool zero(const css_length& l) { return !l.is_predefined() && l.val() == 0; }

bool same_width(const css_length& a, const css_length& b)
{
    if(a.is_predefined() || b.is_predefined()) return a.is_predefined() && b.is_predefined();
    return a.units() == b.units() && a.val() == b.val();
}

// Rows touch where the table leaves no row of spacing between them; boxes
// where neither margin keeps one, and only as wide as each other.
bool touch(const element::ptr& above, const element::ptr& below)
{
    if(row(above))
    {
        element::ptr table = table_of(above);
        return table && zero(table->css().get_border_spacing_y());
    }

    const css_properties &a = above->css(), &b = below->css();
    return same_width(a.get_width(), b.get_width()) && zero(a.get_margins().bottom) && zero(b.get_margins().top);
}

bool alike(const element::ptr& a, const element::ptr& b) { return (row(a) && row(b)) || (block(a) && block(b)); }
} // namespace

void share_rules(const element::ptr& root)
{
    element::ptr before;
    for(auto& child : root->children())
    {
        if(unseen(child) || child->is_white_space()) continue;
        if(before && alike(before, child) && edge(before, true) && edge(child, false) && touch(before, child))
            drop_top(child);
        before = child;
        share_rules(child);
    }
}
} // namespace cg
