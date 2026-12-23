// The widths a mail fixes, let go for a pane it does not fit.
#ifndef CG_LOOSEN_H
#define CG_LOOSEN_H

#include <litehtml.h>

#include <vector>

namespace cg
{
// Every box under `root` may shrink and wrap: no least width, no `nowrap`,
// no width in px but an image's or one of `swatches`, and a break between
// two spans that touch.
void loosen(const litehtml::element::ptr& root, const std::vector<litehtml::element::ptr>& swatches);
// Lets a cell be narrower than the label of an image in it. True when there
// is one: a cut name is the last resort.
bool cut_labels(const litehtml::element::ptr& root);
} // namespace cg

#endif
