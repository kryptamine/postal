// The blank rows between the rows of a table and between a mail's cards.
#ifndef CG_ROW_GAPS_H
#define CG_ROW_GAPS_H

#include <litehtml.h>

namespace cg
{
// After layout: one blank row stands between two cards, and none between
// the one-line rows of a list. True when a gap changed, and the layout must
// run again.
bool settle_row_gaps(const litehtml::element::ptr& root);
} // namespace cg

#endif
