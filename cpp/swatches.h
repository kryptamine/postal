// A legend's squares of colour: fills that show no word.
#ifndef CG_SWATCHES_H
#define CG_SWATCHES_H

#include <litehtml.h>

namespace cg
{
// A fill of no words, a row high and as wide in px: a legend's colour.
// Under a column wide it is a dot between words, and stays one.
bool swatch(const litehtml::element::ptr& el);
// A swatch under `el`, or `el` itself.
bool shows_swatch(const litehtml::element::ptr& el);
// Before layout: each swatch is two columns wide, a square where a cell is
// half as wide as high. 14 px came to one column or two by where it fell,
// and one column is a bar.
void square_swatches(const litehtml::element::ptr& root);
} // namespace cg

#endif
