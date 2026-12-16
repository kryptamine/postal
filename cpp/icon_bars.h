// Icon bars: a row of small picture links and no words, as the networks a
// sender is on. See docs/adr/0006-rendered-view-engine.md.
#ifndef CG_ICON_BARS_H
#define CG_ICON_BARS_H

#include <litehtml.h>

#include <set>

namespace cg
{
// Before the labels size them: the images under `root` no larger than an icon.
std::set<const litehtml::element*> icons_under(const litehtml::element::ptr& root);
// After the labels: hides each box in the last third of the mail's words
// that shows no word and three or more of `icons`, each a link to a page
// of its own.
void drop_icon_bars(const litehtml::element::ptr& root, const std::set<const litehtml::element*>& icons);
} // namespace cg

#endif
