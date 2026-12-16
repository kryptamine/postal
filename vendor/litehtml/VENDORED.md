# litehtml

Vendored from https://github.com/litehtml/litehtml at commit
`69254c75c415a093f89324eaadcd059a47d42c97` (2026-11-18): `include/`, `src/`
(with the bundled gumbo in `src/gumbo/`) and `LICENSE`. Built by `build.rs`.
See `docs/adr/0006-rendered-view-engine.md`.

Postal's changes, marked `Postal:` in the source unless said otherwise:

- `document::rebuild_render_tree` is public in
  `include/litehtml/document.h`, so `cpp/cell_grid.cpp` can rebuild the boxes
  after it snaps the computed styles to whole cells.
- `render_item::split_inlines` in `src/render_item.cpp` recurses only into
  inline children. It went into inline-blocks too, so a link around an
  inline-block button with a block inside cut the button's box in two empty
  halves, one above its label and one below.
- `table_grid::add_cell` in `src/table.cpp` clamps `colspan` to 1..1000 and
  `rowspan` to 1..65534, as HTML parses them. A `colspan="0"` made the cell
  span to the column before the first, a read outside the grid's columns
  that laid the table out differently from run to run.
- `table_grid::finish` in `src/table.cpp` cuts a `rowspan` at the table's last
  row, as HTML does. A cell of `rowspan="3"` in a table of one row gave that
  row no height, and the text after the table was drawn over the cell's.
- `style::parse_text_decoration_line` in `src/style.cpp` skips `none`, the
  value at index 0, which shifted 1 by -1: undefined behaviour on nearly
  every mail.
- `string_id` in `include/litehtml/string_id.h` has `int` as its fixed
  underlying type. Names interned while parsing get ids past the last
  enumerator, out of the range of an enum without one: undefined behaviour
  that UBSan reports on most mail.
- `text_align` in `include/litehtml/css_values.h` has the `-webkit-left`,
  `-webkit-right` and `-webkit-center` values Blink maps an `align`
  attribute and `<center>` to (`html_tag::map_align_attribute`,
  `master_css.h`). They lay out as left, right and centre
  (`css_properties::get_text_align`), and a table does not inherit them
  (`css_properties::compute`): text in a table under `<td align=center>`
  stood centred where a browser sets it left.
- `el_text::set_text` in `include/litehtml/el_text.h` replaces a word's
  text after parsing and measures it again, so `cpp/superscripts.cpp` can
  show the digits of a `<sup>` raised.
- `document_container::split_text` in `src/document_container.cpp` makes
  one `el_space` of a run of spaces, not one per space, and
  `document::create_node` in `src/document.cpp` splits whitespace between
  tags through it too. Each element holds its own styles, a few KB: a mail
  indented for its tables had 45,000 of them, 235 MB to parse.
  Line feeds and tabs stay one element each.
- `render_item_inline_context::calc_intrinsic_size` in
  `src/render_inline_context.cpp` counts a run of `white-space: nowrap`
  words inside wrapping text as one in the box's least width. Only the
  box's own `nowrap` counted, and a `<span>` of it in a cell squeezed by a
  `width=100%` spacer broke as if it had none. `line_box::can_hold` still
  breaks such a run where its box is narrower: in a terminal, text past
  the edge is lost.
- `get_xml_encoding` in `src/encodings.cpp` checks the index against the
  string's size before each read, and fails on a missing closing quote as
  the spec says: it tested the start index against -1, never true, and
  took the rest of the declaration as the encoding. Unreachable from
  Postal, which passes UTF-8 as certain; kept for static analysers.
- `html_tag::draw_background` in `src/html_tag.cpp` moves a table's border
  box under its captions, as it moves the fill. The border was drawn from
  the caption's top, through the caption's words. And
  `render_item_table::_render` in `src/render_table.cpp` tests the
  captions' height after it adds the border's back: a caption as high as
  the border is thick, every one-line caption on a grid of cells, summed
  to 0 and the cells stayed under it.
- What cppcheck and flawfinder flag, for the CASA scan, with no change in
  behaviour: default initialisers for the fields cppcheck finds without one
  (`css_grid.h`, `css_properties.h`, `css_selector.h`,
  `document_container.h`, `font_description.h`, `encodings.cpp`,
  `render_grid.cpp`; unmarked, one line each); gumbo's `strcpy` becomes a
  `memcpy` of the measured size (`util.c`); its printf wrappers carry a
  `format` attribute, and the `vsnprintf` calls with a checked format say
  `flawfinder: ignore` (`util.h`, `error.c`, `os_types.h`); and
  `get_current_template_insertion_mode` reads the mode as an `intptr_t`
  before the cast (`parser.c`).
- `master_css.h` no longer resets a table's `font-size`, `font-weight`
  and `font-style`; `document::finalize_from_external_root` in
  `src/document.cpp` adds that rule in quirks mode only, as Blink's
  `quirks.css` does. In a standards document a table lost the bold of
  the box round it, and showed words a `font-size: 0` wrapper hid.
- `css_properties::compute_font` in `src/css_properties.cpp` takes a
  `rem` font size on the root element as the initial size. It read the
  root's own size, not yet set, as 0: `<html style="font-size:1rem">`
  hid every word sized in `rem`, once a table no longer reset its font.
- `document::to_pixels` in `src/document.cpp` takes `vh` and `vmin` as 0
  and `vmax` as `vw`: a mail has no screen height, and the 1000 rows media
  queries are told made `min-height: 100vh` a thousand blank rows.

To update, replace these directories from a newer commit, apply the changes
again and update the hash.
