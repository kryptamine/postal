// Questions about the mail's elements that the passes before layout share.
#ifndef CG_DOM_H
#define CG_DOM_H

#include <litehtml.h>

#include <string>
#include <vector>

namespace cg
{
bool tag_is(const litehtml::element::ptr& el, const char* tag);
bool in_px(const litehtml::css_length& l);
// Set in per cent.
bool share(const litehtml::css_length& l);
// A `td` or a `th`, whatever the mail displays it as.
bool cell_tag(const litehtml::element::ptr& el);
// `l` in px, or `none` when it is set in another unit or not at all.
float px_or(const litehtml::css_length& l, float none);
// The text a reader sees: litehtml's `get_text` takes in comments too, and
// mail hides whole Outlook tables in conditional ones.
void shown_text(const litehtml::element::ptr& el, std::string& out);
// The fill of `el`, transparent for a word: litehtml computes no styles of
// a word's box, so its own reads as opaque black.
litehtml::web_color fill_of(const litehtml::element::ptr& el);
// A fill that shows on the page: neither transparent nor page-light.
bool filled(const litehtml::element::ptr& el);
// A border of some width in a style that draws, before layout and after.
bool shown(const litehtml::css_border& b);
bool shown(const litehtml::border& b);
// The nearest link around `el`, not `el` itself; null outside one.
litehtml::element::ptr link_of(const litehtml::element::ptr& el);
// Laid out in the line of the words around it. A float is not: litehtml
// computes its `display` as a block's.
bool in_line(const litehtml::element::ptr& el);
// The box whose lines `el` stands in: the nearest around it not inline.
litehtml::element::ptr block_of(const litehtml::element::ptr& el);
// The `td` and `th` of `row`, shown or not.
std::vector<litehtml::element::ptr> cells_of(const litehtml::element::ptr& row);
bool worded(const litehtml::element::ptr& el);
// A border that draws on every side of `el`, in a colour that shows.
bool boxed(const litehtml::element::ptr& el);
// Past this on a side an image is no icon: a store's badge is.
const float ICON_PX = 64;
// An image no larger than an icon on either side it sets.
bool sized_icon(const litehtml::element::ptr& img);
// No child of `el` shows: each is hidden, or blank text.
bool bare(const litehtml::element::ptr& el);
// `b` no longer draws or takes room.
void hide(litehtml::css_border& b);
// The table's own rows, under its sections but not in a table inside it.
std::vector<litehtml::element::ptr> rows_of(const litehtml::element::ptr& table);
// A cell of the table's own spans more than one `colspan` or `rowspan`.
bool spanned(const litehtml::element::ptr& table, const char* attr);
// The nearest table around `el`; null outside one.
litehtml::element::ptr table_of(const litehtml::element::ptr& el);
// Where the layout put what `el` shows: each word, or image, under it.
void leaf_boxes(const litehtml::element::ptr& el, std::vector<litehtml::position>& out);
} // namespace cg

#endif
