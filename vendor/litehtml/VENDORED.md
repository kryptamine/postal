# litehtml

Vendored from https://github.com/litehtml/litehtml at commit
`9e829c8ecd492cdcaeb26f003621e228a1042f0d` (2026-12-22): `include/`, `src/`
(with the bundled gumbo in `src/gumbo/`) and `LICENSE`. Built by `build.rs`.
See `docs/adr/0006-rendered-view-engine.md`.

Postal's changes, marked `Postal:` in the source unless said otherwise:

- `document::rebuild_render_tree` is public in
  `include/litehtml/document.h`, so `cpp/cell_grid.cpp` can rebuild the boxes
  after it snaps the computed styles to whole cells.
- `table_grid::finish` in `src/table.cpp` cuts a `rowspan` at the table's last
  row, as HTML does. A cell of `rowspan="3"` in a table of one row gave that
  row no height, and the text after the table was drawn over the cell's.
- `text_align` in `include/litehtml/css_values.h` has the `-webkit-left`,
  `-webkit-right` and `-webkit-center` values Blink maps an `align`
  attribute and `<center>` to (`html_tag::map_align_attribute`, unmarked
  where `el_div.cpp`, `el_para.cpp`, `el_td.cpp` and `el_tr.cpp` call it,
  and `master_css.h`). They lay out as left, right and centre
  (`css_properties::get_text_align`), and a table does not inherit them
  (`css_properties::compute`): text in a table under `<td align=center>`
  stood centred where a browser sets it left.
- `el_text::set_text` in `include/litehtml/el_text.h` replaces a word's
  text after parsing and measures it again, so `cpp/superscripts.cpp` can
  show the digits of a `<sup>` raised. A space set to no text takes no room
  (`compute_styles` in `src/el_text.cpp`), where it stayed one space:
  `cpp/fluid_rows.cpp` closes the one between two columns.
- `document_container::split_text` in `src/document_container.cpp` makes
  one `el_space` of a run of spaces, not one per space, and
  `document::create_node` in `src/document.cpp` splits whitespace between
  tags through it too. Each element holds its own styles, a few KB: a mail
  indented for its tables had 45,000 of them, 235 MB to parse.
  Line feeds and tabs stay one element each.
  It breaks no line after a hyphen, as upstream does: that cut addresses
  and links in two.
- A line may break at a `<wbr>`: `follows_wbr` in `src/document.cpp`.
  Upstream keeps text that no space parts on one line, and mail servers
  put a `<wbr>` in long links.
- `el_text::allow_soft_wrap_before` in `include/litehtml/el_text.h` lets a
  line break before a word that touches the one before it, for a mail too
  wide for its pane (`cpp/loosen.cpp`).
- `el_image::set_image` in `include/litehtml/el_image.h` gives the box an
  image of the container's by id and leaves its styles, so
  `cpp/image_labels.cpp` can show a label in it.
- `render_item_image::calc_intrinsic_size` in `src/render_image.cpp` takes
  the width an image sets as its least one, and shrinks an image sized by a
  share of its box only when it sets a `min-width`. A label is text: a cell
  sized without it cut the name short, or against the next one.
- `css_properties::compute` in `src/css_properties.cpp` does not read
  `direction`, `text-overflow`, `overflow-wrap`, `word-break` and
  `table-layout`, which keep their initial values. A user style cannot do
  it: an author's `!important` wins over it. On a grid of cells they cut
  words short, or in two, and a terminal orders right-to-left text itself.
- `master_css.h` leaves out upstream's `text-align` of a table and a `th`
  and its rules for the blocks in an `align`ed one, unmarked:
  `cpp/alignment.cpp` moves those blocks, and a `th` stays on the left.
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
- `document::to_pixels` in `src/document.cpp` takes `vh` and `vmin` as 0
  and `vmax` as `vw`: a mail has no screen height, and the 1000 rows media
  queries are told made `min-height: 100vh` a thousand blank rows.
- `css_properties::line_inset` in `include/litehtml/css_properties.h` leaves
  a part of a block free of its lines, half on each side, at the one width it
  is set for: `_render_content` and `new_box` in
  `src/render_inline_context.cpp`. The block reports the width its lines took
  without it, read from `max_line_width`, so nothing around it moves.
  `cpp/even_lines.cpp` breaks centred lines evenly with it.

To update, replace these directories from a newer commit, apply the changes
again and update the hash.
