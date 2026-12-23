#include "row_borders.h"

#include "dom.h"
#include "geometry.h"
#include "hidden.h"

#include <algorithm>
#include <cstdlib>

using namespace litehtml;

namespace cg
{
namespace
{
bool row(const element::ptr& el) { return el->css().get_display() == display_table_row; }

long rows_spanned(const element::ptr& cell)
{
    const char* span = cell->get_attr("rowspan");
    return span ? std::max(std::strtol(span, nullptr, 10), 1L) : 1;
}

void add_ending(const element::ptr& el, EndingCells& out)
{
    std::vector<element::ptr> rows;
    for(auto& child : el->children())
    {
        if(row(child) && !unseen(child)) rows.push_back(child);
        add_ending(child, out);
    }

    for(size_t i = 0; i < rows.size(); i++)
        for(auto& cell : cells_of(rows[i]))
        {
            size_t below = std::min(size_t(rows_spanned(cell)) - 1, rows.size() - 1 - i);
            out[rows[i + below].get()].push_back(cell);
        }
}

void set_edge(const element::ptr& cell, css_border css_borders::* edge, const css_border& rule)
{
    css_borders b = cell->css().get_borders();
    if(shown(b.*edge)) return;
    b.*edge = rule;
    cell->css().set_borders(b);
}

// A rule under each row sets it apart from the next already.
void drop_thin_padding(const element::ptr& cell)
{
    css_margins p = cell->css().get_padding();
    float top = px_or(p.top, 0);
    if(top <= 0 || top >= CH) return;
    p.top.set_value(0, css_units_px);
    cell->css().set_padding(p);
}

void to_cells(const element::ptr& el, const EndingCells& ending)
{
    for(auto& child : el->children()) to_cells(child, ending);
    if(!row(el)) return;
    css_borders b = el->css().get_borders();
    if(el->css().get_border_collapse() == border_collapse_collapse)
    {
        std::vector<element::ptr> cells = cells_of(el);
        if(shown(b.top))
            for(auto& cell : cells) set_edge(cell, &css_borders::top, b.top);
        if(shown(b.bottom))
        {
            for(auto& cell : cells) drop_thin_padding(cell);
            if(auto last = ending.find(el.get()); last != ending.end())
                for(auto& cell : last->second) set_edge(cell, &css_borders::bottom, b.bottom);
        }
    }

    for(css_border* side : {&b.top, &b.bottom, &b.left, &b.right}) hide(*side);
    el->css().set_borders(b);
}

void keep_one(const std::vector<element::ptr>& cells, css_border css_borders::* edge, const element::ptr& kept)
{
    for(auto& cell : cells)
        if(!shown(cell->css().get_borders().*edge)) return;
    for(auto& cell : cells)
    {
        if(cell == kept) continue;
        css_borders b = cell->css().get_borders();
        hide(b.*edge);
        cell->css().set_borders(b);
    }
}
} // namespace

EndingCells ending_cells(const element::ptr& root)
{
    EndingCells out;
    add_ending(root, out);
    return out;
}

void borders_to_cells(const element::ptr& root) { to_cells(root, ending_cells(root)); }

void one_rule(const element::ptr& row)
{
    std::vector<element::ptr> cells = cells_of(row);
    cells.erase(std::remove_if(cells.begin(), cells.end(), unseen), cells.end());
    // Cells with a border at the side are boxes, and each keeps its own.
    bool boxes = std::any_of(cells.begin(), cells.end(), [](const element::ptr& cell) {
        const css_borders& b = cell->css().get_borders();
        return shown(b.left) || shown(b.right);
    });
    if(cells.empty() || boxes) return;
    keep_one(cells, &css_borders::top, cells.front());
    keep_one(cells, &css_borders::bottom, cells.back());
}
} // namespace cg
