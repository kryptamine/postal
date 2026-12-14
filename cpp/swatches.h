// A legend's squares of colour: fills that show no word.
#ifndef CG_SWATCHES_H
#define CG_SWATCHES_H

#include <litehtml.h>

#include <vector>

namespace cg
{
// A fill that shows nothing, under a row and a half high and as wide in px,
// as the mail set it. Under a column wide it is a dot between words.
bool swatch(const litehtml::element::ptr& el);
// A swatch under `el`, or `el` itself.
bool shows_swatch(const litehtml::element::ptr& el);
// Before layout: each swatch is two columns wide, a square where a cell is
// half as wide as high. 14 px came to one column or two by where it fell,
// and one column is a bar. Returns the swatches.
std::vector<litehtml::element::ptr> square_swatches(const litehtml::element::ptr& root);
} // namespace cg

#endif
