#include "shared_rules.h"

#include "dom.h"
#include "hidden.h"
#include "row_borders.h"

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

// Every rule of the mail. A row's edge is that of its cells: `borders_to_cells`.
class Rules
{
  public:
    explicit Rules(const element::ptr& root) : ending(ending_cells(root)) {}

    [[nodiscard]] bool edge(const element::ptr& el, bool bottom) const
    {
        std::vector<element::ptr> boxes = owners(el, bottom);
        boxes.erase(std::remove_if(boxes.begin(), boxes.end(), unseen), boxes.end());
        return !boxes.empty() && std::all_of(boxes.begin(), boxes.end(), [bottom](const element::ptr& e) {
            const css_borders& b = e->css().get_borders();
            return shown(bottom ? b.bottom : b.top);
        });
    }

    void drop_edge(const element::ptr& el, bool bottom) const
    {
        for(auto& box : owners(el, bottom))
        {
            css_borders b = box->css().get_borders();
            hide(bottom ? b.bottom : b.top);
            box->css().set_borders(b);
        }
    }

    void share(const element::ptr& root) const;

  private:
    EndingCells ending;

    [[nodiscard]] std::vector<element::ptr> owners(const element::ptr& el, bool bottom) const
    {
        if(!row(el)) return {el};
        if(!bottom) return cells_of(el);
        auto cells = ending.find(el.get());
        return cells == ending.end() ? std::vector<element::ptr>{} : cells->second;
    }

    void share_with_child(const element::ptr& box, bool bottom) const;
};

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
        element::ptr table = above->parent();
        while(table && table->css().get_display() != display_table) table = table->parent();
        return table && zero(table->css().get_border_spacing_y());
    }

    const css_properties &a = above->css(), &b = below->css();
    return same_width(a.get_width(), b.get_width()) && zero(a.get_margins().bottom) && zero(b.get_margins().top);
}

bool alike(const element::ptr& a, const element::ptr& b) { return (row(a) && row(b)) || (block(a) && block(b)); }

bool row_group(const element::ptr& el)
{
    style_display d = el->css().get_display();
    return d == display_table_row_group || d == display_table_header_group || d == display_table_footer_group;
}

// The first or last box `el` shows, through the row groups of a table.
element::ptr outermost(const element::ptr& el, bool last)
{
    element::ptr found;
    for(auto& child : el->children())
    {
        if(unseen(child) || child->is_white_space() || child->is_comment()) continue;
        if(!found || last) found = child;
    }

    return found && row_group(found) ? outermost(found, last) : found;
}

// Nothing keeps `child` off that edge of `box`, the box it is first or
// last in: a table's spacing for a row, the child's margin for a block.
bool flush(const element::ptr& box, const element::ptr& child, bool bottom)
{
    const css_properties& css = box->css();
    const css_margins &p = css.get_padding(), &m = child->css().get_margins();
    if(!zero(bottom ? p.bottom : p.top)) return false;
    if(row(child)) return css.get_display() == display_table && zero(css.get_border_spacing_y());
    return block(box) && block(child) && zero(bottom ? m.bottom : m.top);
}

// A box's own border and the rule its first or last child draws flush
// against it are one line in a browser, and two rows of rules here.
void Rules::share_with_child(const element::ptr& box, bool bottom) const
{
    const css_borders& b = box->css().get_borders();
    if(!shown(bottom ? b.bottom : b.top)) return;
    element::ptr child = outermost(box, bottom);
    if(child && edge(child, bottom) && flush(box, child, bottom)) drop_edge(child, bottom);
}

void Rules::share(const element::ptr& root) const
{
    share_with_child(root, false);
    share_with_child(root, true);
    element::ptr before;
    for(auto& child : root->children())
    {
        if(unseen(child) || child->is_white_space()) continue;
        if(before && alike(before, child) && edge(before, true) && edge(child, false) && touch(before, child))
            drop_edge(child, false);
        before = child;
        share(child);
    }
}
} // namespace

void share_rules(const element::ptr& root) { Rules(root).share(root); }
} // namespace cg
