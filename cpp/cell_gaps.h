// Table cells whose words would touch what the next cell shows.
#ifndef CG_CELL_GAPS_H
#define CG_CELL_GAPS_H

#include <litehtml.h>

namespace cg
{
// Before layout: a cell with words, beside one with words or a swatch, is a
// column of padding off it where nothing else sets them apart. In 600 px
// the table spread them; in 74 columns `Support` met `Unsubscribe`.
void gap_cells(const litehtml::element::ptr& root);
} // namespace cg

#endif
