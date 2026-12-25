// The cells the layout drew an element's words and images on.
#ifndef CG_WORD_CELLS_H
#define CG_WORD_CELLS_H

#include "grid.h"

#include <litehtml.h>

#include <functional>
#include <vector>

namespace cg
{
// One box for each word, space or image under `el` that takes room.
std::vector<Box> word_cells(const litehtml::element::ptr& el);
// Calls `f` on each of those cells the grid has. False when `el` has none.
bool each_cell(Grid& grid, const litehtml::element::ptr& el, const std::function<void(cg_cell&)>& f);
} // namespace cg

#endif
