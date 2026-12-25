// The widths a table's cells ask for. A layout writes the width of a column
// into each cell of it, and the next one shares the table out anew by them.
#ifndef CG_CELL_WIDTHS_H
#define CG_CELL_WIDTHS_H

#include <litehtml.h>

#include <utility>
#include <vector>

namespace cg
{
class CellWidths
{
  public:
    explicit CellWidths(const litehtml::element::ptr& root);
    void restore() const;

  private:
    std::vector<std::pair<litehtml::element::ptr, litehtml::css_length>> kept;
};
} // namespace cg

#endif
