// Which rows go on from the one above, where the pane broke a line.
#ifndef CG_WRAPS_H
#define CG_WRAPS_H

#include "grid.h"

#include <litehtml.h>

namespace cg
{
// Flags the first glyph of each such row, after the mail is drawn. A row
// that shows words of two boxes, as columns do, goes on from none.
void mark_wraps(const litehtml::element::ptr& root, Grid& grid);
} // namespace cg

#endif
