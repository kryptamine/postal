#include "emptied_columns.h"

#include "dom.h"
#include "geometry.h"

#include <algorithm>
#include <cstdlib>
#include <utility>

using namespace litehtml;

namespace cg
{
namespace
{
// What a column emptied of its pictures keeps of its width.
const float GUTTER_PX = 2 * CW;

bool hidden(const element::ptr& el) { return el->css().get_display() == display_none; }

bool header(const element::ptr& row)
{
    if(tag_is(row->parent(), "thead")) return true;
    for(auto& c : cells_of(row))
        if(!tag_is(c, "th")) return false;
    return true;
}

void clear_border(const element::ptr& c, bool right)
{
    css_borders b = c->css().get_borders();
    css_border& e = right ? b.right : b.left;
    e.style = border_style_none;
    e.width = css_length(0, css_units_px);
    c->css().set_borders(b);
}

// Every row has the cell at `column` in the same place only without spans.
// A header names the column, so over a single row it may be the row's
// caption instead, and the column stays. False when it stays.
bool drop_column(const element::ptr& table, size_t column, const Contents& contents)
{
    if(spanned(table, "colspan") || spanned(table, "rowspan")) return false;
    std::vector<element::ptr> rows;
    int body = 0;
    bool named = false;
    for(auto& row : rows_of(table))
    {
        std::vector<element::ptr> cells = cells_of(row);
        if(hidden(row) || column >= cells.size()) continue;
        rows.push_back(row);
        bool empty = contents.of(cells[column].get()).shows_nothing();
        if(header(row)) named = named || !empty;
        else if(empty) body++;
        else return false;
    }
    if(body == 0 || (named && body < 2)) return false;

    // A rule between the column and its neighbour ruled off what is gone.
    for(auto& row : rows)
    {
        std::vector<element::ptr> cells = cells_of(row);
        cells[column]->css().set_display(display_none);
        if(column + 1 == cells.size() && column > 0) clear_border(cells[column - 1], true);
        if(column == 0 && cells.size() > 1) clear_border(cells[1], false);
    }

    return true;
}

int columns_spanned(const element::ptr& c)
{
    const char* span = c->get_attr("colspan");
    return span ? std::max(1, int(std::strtol(span, nullptr, 10))) : 1;
}

// Each cell `row` shows, with the column it starts at past the spans
// before it.
std::vector<std::pair<element::ptr, int>> placed(const element::ptr& row)
{
    std::vector<std::pair<element::ptr, int>> out;
    int at = 0;
    for(auto& c : cells_of(row))
    {
        if(hidden(c)) continue;
        out.emplace_back(c, at);
        at += columns_spanned(c);
    }

    return out;
}

// A column left empty beside a spanning row cannot go, and its cells still
// claimed the picture's width: half the pane stood blank beside a card.
// It keeps a gutter, which set the card's words off its frame.
void narrow_column(const element::ptr& table, const element::ptr& emptied, const Contents& contents)
{
    if(spanned(table, "rowspan")) return;
    int column = 0;
    for(auto& [c, at] : placed(emptied->parent()))
        if(c == emptied) column = at;
    // A cell spanning columns claims no width for any one of them.
    std::vector<element::ptr> cells;
    for(auto& row : rows_of(table))
    {
        if(hidden(row)) continue;
        for(auto& [c, at] : placed(row))
        {
            if(at != column || columns_spanned(c) > 1) continue;
            if(!contents.of(c.get()).shows_nothing()) return;
            cells.push_back(c);
        }
    }

    for(auto& c : cells)
    {
        css_properties& css = c->css();
        css.set_width(css_length(std::min(px_or(css.get_width(), GUTTER_PX), GUTTER_PX), css_units_px));
        css.set_min_width(css_length(0, css_units_px));
        css_margins p = css.get_padding();
        p.left = p.right = css_length(0, css_units_px);
        css.set_padding(p);
    }
}
} // namespace

void give_up_column(const element::ptr& emptied, const Contents& contents)
{
    element::ptr table = table_of(emptied->parent());
    if(!table || hidden(emptied)) return;
    std::vector<element::ptr> siblings = cells_of(emptied->parent());
    auto column = size_t(std::find(siblings.begin(), siblings.end(), emptied) - siblings.begin());
    if(!drop_column(table, column, contents)) narrow_column(table, emptied, contents);
}
} // namespace cg
