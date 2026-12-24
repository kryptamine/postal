// The columns of a fluid layout that a gone picture left showing nothing.
#ifndef CG_EMPTIED_FLUID_COLUMNS_H
#define CG_EMPTIED_FLUID_COLUMNS_H

#include "contents.h"

#include <litehtml.h>

#include <vector>

namespace cg
{
// Before layout: such a column leaves its row, in a pane `pane` px wide,
// and the columns left share its width; one left alone is a block of the
// full width.
void give_up_fluid_columns(const litehtml::element::ptr& root, const std::vector<litehtml::element::ptr>& pictures,
                           const Contents& contents, float pane);
} // namespace cg

#endif
