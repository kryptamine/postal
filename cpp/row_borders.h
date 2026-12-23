// The borders of table rows, which litehtml does not draw: the cells do.
#ifndef CG_ROW_BORDERS_H
#define CG_ROW_BORDERS_H

#include <litehtml.h>

#include <map>
#include <vector>

namespace cg
{
// By row, the cells whose last row it is: one that spans rows ends below
// the row that holds it.
using EndingCells = std::map<const litehtml::element*, std::vector<litehtml::element::ptr>>;
EndingCells ending_cells(const litehtml::element::ptr& root);

// Leaves every row under `root` without a border of its own. In a table that
// collapses its borders the cells take it; in any other it is not to be seen.
void borders_to_cells(const litehtml::element::ptr& root);

// The rule all the cells of `row` share is drawn once, over the first or
// under the last, when they are stacked one under another.
void one_rule(const litehtml::element::ptr& row);
} // namespace cg

#endif
