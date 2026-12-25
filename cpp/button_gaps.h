// The row a button's padding gave it over and under, kept blank between it
// and the words there.
#ifndef CG_BUTTON_GAPS_H
#define CG_BUTTON_GAPS_H

#include "buttons.h"

#include <litehtml.h>

#include <vector>

namespace cg
{
// After layout: each of `buttons` with words on the row right over or under
// it gets a row between. True when one did, and the layout must run again.
bool part_buttons(const litehtml::element::ptr& root, const std::vector<Button>& buttons);
} // namespace cg

#endif
