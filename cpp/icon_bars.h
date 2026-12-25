// Icon bars: a row of small picture links and no words, as the networks a
// sender is on. See docs/adr/0006-rendered-view-engine.md.
#ifndef CG_ICON_BARS_H
#define CG_ICON_BARS_H

#include <litehtml.h>

#include <set>

namespace cg
{
// Hides each box in the last third of the mail's words that shows no word
// and three or more of `icons`, each a link to a page of its own. With it, or
// where its icons all went before, goes its caption.
void drop_icon_bars(const litehtml::element::ptr& root, const std::set<const litehtml::element*>& icons);
} // namespace cg

#endif
