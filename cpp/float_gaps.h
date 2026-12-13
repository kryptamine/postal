// Floats whose words would touch the text that flows beside them.
#ifndef CG_FLOAT_GAPS_H
#define CG_FLOAT_GAPS_H

#include <litehtml.h>

namespace cg
{
// Before layout: a float as wide as its words gets a column of margin on
// the side text flows past, where it has none. A line that just fits
// ended at the float's first glyph: `3:41 UTC` met `ID: 23cc`.
void gap_floats(const litehtml::element::ptr& root);
} // namespace cg

#endif
