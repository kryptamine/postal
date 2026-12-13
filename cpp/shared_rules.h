// Two rules a browser draws as one thicker line.
#ifndef CG_SHARED_RULES_H
#define CG_SHARED_RULES_H

#include <litehtml.h>

namespace cg
{
// After the snap: a box or a table row whose top border meets the bottom
// border of the one before, with no gap, loses its top. Two 1 px lines
// read as one in a browser; here they were two rows of rules. So does
// the first or last child whose rule lies flush against its box's border.
void share_rules(const litehtml::element::ptr& root);
} // namespace cg

#endif
