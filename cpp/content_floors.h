// Boxes beside a neighbour, kept as wide as what they hold.
#ifndef CG_CONTENT_FLOORS_H
#define CG_CONTENT_FLOORS_H

#include <litehtml.h>

namespace cg
{
// After a layout: an inline block or float of a width in px, narrower than
// what it holds and with a box of words after it, grows to that and a cell.
// True when one grew.
bool widen_to_content(const std::shared_ptr<litehtml::render_item>& root);
} // namespace cg

#endif
