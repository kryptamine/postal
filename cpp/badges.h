// Badges: a mark of a few cells on a small fill of its own, as the 1, 2, 3
// of a mail's steps.
#ifndef CG_BADGES_H
#define CG_BADGES_H

#include "contents.h"

#include <litehtml.h>

namespace cg
{
// Before layout: each badge under `root` loses its fill and its mark takes
// the fill's colour, so it reads as a coloured mark, not as a block.
void unfill_badges(const litehtml::element::ptr& root, const Contents& contents);
} // namespace cg

#endif
