#include "wraps.h"

#include "hidden.h"
#include "text.h"

#include <vector>

using namespace litehtml;

namespace cg
{
namespace
{
struct Origin
{
    // Which line of the mail's the word is of, up to a break or the end of a
    // box; 0 where there is no word, as at the marker of a list.
    int line = 0;
    bool spaced = false;
    // It touches the box or the picture before it, or stands in one that
    // touches the word before: no space, and no word broken either.
    bool parted = false;
};

// The words of a row, first to last.
struct Row
{
    int first = -1;
    int line = 0;
    // It starts with a glyph that is no word of the mail.
    bool marked = false;
    bool mixed = false;
};

class Wraps
{
  public:
    explicit Wraps(Grid& grid) : grid(grid), origins(grid.drawn.size()) {}

    void walk(const element::ptr& el)
    {
        if(el->is_comment() || el->css().get_display() == display_none) return;
        if(el->is_break()) return end_line();
        if(el->is_text() || el->children().empty()) return place(el);
        if(aside(el))
        {
            Wraps beside(*this);
            beside.end_line();
            for(auto& child : el->children()) beside.walk(child);
            origins = std::move(beside.origins);
            lines = beside.lines;
            return;
        }

        bool within = in_line(el), box = el->css().get_display() != display_inline;
        if(!within) end_line();
        parted |= box;
        for(auto& child : el->children()) walk(child);
        parted |= box;
        if(!within) end_line();
    }

    void mark()
    {
        Row above;
        for(int r = 0; r < grid.rows(); r++)
        {
            Row row = read(r);
            bool same = row.line && row.line == above.line && !row.marked && !row.mixed && !above.mixed;
            if(same)
                if(const Origin& first = origin(r, row.first); first.spaced || !first.parted)
                    grid.at(r, row.first)->flags |= CG_WRAPPED | (first.spaced ? CG_WRAPPED_SPACE : 0);
            above = row;
        }
    }

  private:
    Grid& grid;
    std::vector<Origin> origins;
    // Ids: the last line begun, of any box, and the one the next word is in.
    int lines = 1, line = 1;
    bool spaced = false, parted = false;

    // Out of the line it stands in, which goes on past it.
    static bool aside(const element::ptr& el)
    {
        element_position at = el->css().get_position();
        return el->css().get_float() != float_none || at == element_position_absolute || at == element_position_fixed;
    }

    // A box one row high is as a word of the line it stands in, unless the
    // mail sets its width, as it does for a column.
    static bool in_line(const element::ptr& el)
    {
        style_display display = el->css().get_display();
        if(display == display_inline) return true;
        if(display != display_inline_block || !el->css().get_width().is_predefined()) return false;
        if(!el->get_render_item()) return false;
        Box box = cells_of(el->get_placement());
        return box.r0 == box.r1;
    }

    void end_line()
    {
        line = ++lines;
        spaced = parted = false;
    }

    [[nodiscard]] Origin& origin(int row, int col) { return origins[size_t(row) * size_t(grid.cols) + size_t(col)]; }

    void place(const element::ptr& el)
    {
        std::string text;
        if(el->is_text()) el->get_text(text);
        if(el->is_space() || (el->is_text() && squeezed(text).empty()))
        {
            spaced = true;
            return;
        }

        if(unseen(el) || !el->get_render_item()) return;
        Box box = cells_of(el->get_placement()).within({0, grid.rows() - 1, 0, grid.cols - 1});
        parted |= !el->is_text();
        for(int r = box.r0; r <= box.r1; r++)
            for(int c = box.c0; c <= box.c1; c++) origin(r, c) = {line, spaced, parted};
        if(box.r0 <= box.r1 && box.c0 <= box.c1) spaced = false, parted = !el->is_text();
    }

    Row read(int r)
    {
        Row row;
        for(int c = 0; c < grid.cols; c++)
        {
            const cg_cell& cell = grid.drawn[size_t(r) * size_t(grid.cols) + size_t(c)];
            if(!(cell.flags & CG_TEXT) || (cell.flags & CG_WIDE_TAIL) || is(cell, " ")) continue;
            int of = origin(r, c).line;
            if(!of && !row.line) row.marked = true;
            else if(!row.line) row.line = of, row.first = c;
            else if(of != row.line) row.mixed = true;
        }

        return row;
    }
};
} // namespace

void mark_wraps(const element::ptr& root, Grid& grid)
{
    Wraps wraps(grid);
    wraps.walk(root);
    wraps.mark();
}
} // namespace cg
