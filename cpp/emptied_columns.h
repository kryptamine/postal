// The table column a gone picture left showing nothing.
#ifndef CG_EMPTIED_COLUMNS_H
#define CG_EMPTIED_COLUMNS_H

#include "contents.h"

#include <litehtml.h>

namespace cg
{
// The column of `emptied`, a cell that shows nothing, goes whole where
// every row has it in the same place; beside a spanning row it narrows to
// a gutter. A column in which another cell shows something stays.
void give_up_column(const litehtml::element::ptr& emptied, const Contents& contents);
} // namespace cg

#endif
