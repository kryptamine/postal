# HTML mail is laid out by litehtml, in a process of its own

The rendered View shows an HTML Message the way a mail client lays it out:
table columns, coloured blocks, buttons, borders, text styles. It needs an
HTML and CSS layout engine that Postal can feed its own font metrics, since
every glyph is one terminal cell. The text View (`html2text`) stays beside it,
one key away.

## Decision

[litehtml](https://github.com/litehtml/litehtml) (BSD-3-Clause, with gumbo,
Apache-2.0) is vendored in `vendor/litehtml/` and compiled by `build.rs` with
`cc`. A C++ container in `cpp/` supplies the metrics and draws into a flat
buffer of cells: `cell_grid.cpp` draws into the cells of `grid.cpp`,
`hidden.cpp` hides invisible elements and preheaders before layout,
`borders.cpp` draws borders with junctions and line styles,
`snap.cpp` snaps the styles before layout, `floated_cells.cpp` keeps a
floated cell in its row, `regrouped_cells.cpp` sets a cell shown as a
table group as a block, `row_heights.cpp` makes a row as high as its
cells ask, `alignment.cpp` sets text left and `even_lines.cpp` breaks
centred lines evenly, from the column widths `cell_widths.cpp` keeps,
`image_labels.cpp` decides each image, `icon_bars.cpp` drops a bar of
networks, `said_already.cpp` finds an alt the
mail says in words, `mail_words.cpp` holds the mail's words in reading
order, `alt_names.cpp` names it, `link_names.cpp` names a bare picture
link, `shared_prefix.cpp` finds the words a row of icons
share, `label_widths.cpp` sizes each label, `picture_boxes.cpp` fits or
drops the boxes round pictures, `emptied_columns.cpp` the table column
one left empty and `emptied_fluid_columns.cpp` that of a fluid layout,
`fluid_columns.cpp` tells such columns and `fluid_rows.cpp` fits a row of
them in cells, `row_gaps.cpp` sets cards apart and closes up a
list, `button_gaps.cpp` sets a button off the words round it,
`buttons.cpp` and `titles.cpp` collapse buttons and cover bands
with `collapse.cpp`, `contents.cpp` gathers what
each element shows for those passes in one walk, `row_borders.cpp` draws the rules of
table rows, `form_controls.cpp` bounds the controls of a form, `loosen.cpp`,
`stacking.cpp` and `word_breaks.cpp` make a mail too wide fit,
`content_floors.cpp` widens a box of px that its neighbour drew over,
`cell_gaps.cpp` sets the words of two cells apart, `float_gaps.cpp` those
of a float and the text beside it, `swatches.cpp` squares a legend's
colours, `superscripts.cpp` raises the digits
of a `<sup>`, `font_sizes.cpp` tells the small print and the headings,
`word_cells.cpp` the cells a word is drawn on,
`wraps.cpp` the rows that go on from the one above (ADR 0045), and
`colour.cpp`, `text.cpp` and `dom.cpp` hold the colour, cell-width and
element helpers.

- Every glyph is one cell of 8×16 CSS px, two for a wide one, and every font
  is one row high. A 600 px mail is 75 columns. `font-size` never changes the
  cell: large text is bold, and under 4 px it takes no room, which keeps the
  `font-size:0` whitespace trick of MJML and Outlook layouts working. Every
  box's line height is one row, set in the snap rather than a user style:
  litehtml let an author's `line-height: 1.25 !important` win, and a title
  had a blank row between its lines. This changed 9 of 473 cached mails.
- Before layout, vertical margins, paddings and heights snap to whole rows,
  horizontal ones to whole columns, and a shown border is one cell thick; an
  `<hr>` or an empty zero-height bordered block keeps only its top border, or
  four would box nothing in. Under a shown border, vertical padding short of a
  row is dropped: the border is a row of its own already, and a 12 px padding
  made a button five rows high. A border the colour of the fill it sits on
  goes, as a browser cannot show it, unless that fill is page-light or grey
  and may itself give way to the terminal, when the border is the box's only
  shape. A transparent border takes no room either. Half a row rounds up above
  a box and down below it, so the 8 px under a paragraph and the 8 px over the
  next make one row. Collapsed table borders become separate ones with no
  spacing: litehtml gives each cell half a collapsed border, which puts the
  rule between two rows. A height or min-height in per cent goes: a mail has
  no page height, and litehtml took the share of its 1000-row viewport. A
  table cell takes no `min-width` or `max-width`, as in Blink: a fluid column
  of `display: table-cell; max-width: 320px` stood at half the pane. This
  changed 14 of 911 cached mails. A row is as high as the highest of its cells
  asks: litehtml read only the row's own height, and a spacer cell of
  `height="32"` took no room, so the lines of a receipt ran together. A
  bordered block of `width: 100%` takes its container's width: it spilt by its
  borders, 2 px in a browser and two columns here. A box or a table row whose
  top border meets the bottom border of the one before, with no margin or
  spacing between, loses its top (`shared_rules.cpp`): a browser draws the two
  as one thicker line, and here they were two rows of rules between the cards
  of a digest. This changed 40 of 861 cached mails. So does the first or last
  child whose rule lies flush against its own box's border: the last row of a
  details table drew its rule over the table's. An empty fill up to half a row
  high, four columns wide or more and not the colour under it, is a rule in
  its colour, a top border: it covered no cell's centre, and the line under an
  Outlook signature or between a receipt's sections left only blank rows. This
  changed 144 of 911 cached mails, a row each. Margins collapse where litehtml
  added them: a list item takes the top and bottom margins of its first and
  last child, as a block does, and an empty block's own margins collapse
  through it. A `<li><p>` stood two rows from the item before, and an unclosed
  `<p>` left two blank rows. This changed 84 of 911 cached mails. Inline
  padding under a column round a page-light fill goes: the fill gives way to
  the terminal, and `<code>` padded 4 px stood a space before the comma after
  it. With no fill, padding is a gap between two words and stays.
- Backgrounds fill the cells whose centre lies in the box; text rows use the
  same rule. Translucent text and border colours blend onto the fill under
  them (or white on the page), so `rgba(0,0,0,0.5)` reads as secondary text
  rather than full ink. A box's own background stops inside its border
  (`background-clip: padding-box`), as a 1px border looks; a cell thick, it
  would ring the line in the fill. Borders are drawn as `─ │ ┌ ┐ └ ┘` after
  the text, on cells without text; touching edges join into `├ ┤ ┬ ┴ ┼`,
  dashed and dotted edges draw as `┄ ┆`, double ones as `═ ║`, and a corner
  rounded 4 px or more draws as `╭ ╮ ╰ ╯`, as does the frame of a rounded
  section.
- Elements hidden by `visibility: hidden`, inline `opacity: 0`, collapsed
  `max-height: 0; overflow: hidden` without a border, `[hidden]`, `<template>`
  or `<noscript>` become `display: none` before image and layout passes
  (`hidden.cpp`), and zero-font or transparent text nodes are ignored by text
  scans: hidden preheaders neither leak onto the screen nor stop the sender's
  logo right after them from being dropped.
- Text in `<del>`, `<s>`, `<strike>` or `text-decoration: line-through` is
  drawn crossed out (`CG_STRIKE`), and `<code>`, `<pre>`, `<kbd>`, `<samp>` in
  no colour of their own take Postal's code style (`CG_CODE`). A single-row
  inline link set in ordinary ink beside plain words with no fill and no CSS
  underline is underlined so it reads as clickable; multi-line cards and
  standalone links keep their author's style. `text-transform` maps ASCII,
  Latin-1 and Cyrillic case including `capitalize`, and grapheme clusters
  handle BMP emoji, variation selectors (`U+FE0F`), skin tones, flags and ZWJ
  sequences in both width measurement and grid placement. The clusters and
  their widths come from `unicode-segmentation` and `unicode-width` through
  `cg_measure` in `src/render/litehtml.rs`, the crates the frame is drawn
  with: a table of widths in C++ gave each Thai mark a column, and the borders
  of a receipt stood ragged. This changed 14 of 489 cached mails besides it. A
  cell holds 32 bytes of glyph, since a ZWJ family emoji takes 25; 16 cut it
  to a broken sequence.
- A box with all four borders round every glyph of the mail only frames the
  page, a frame round every line of it, and prints as blank cells. It stays
  in the grid (`CG_PAGE_BOX`), so a section against it still takes it as its
  shape and gets no frame of its own; with it gone, a card's light fill and
  a band at its top were framed apart, one frame cutting through the other.
- An icon label takes its whole `alt`, up to 16 columns, and a column
  after it: cut, `Insta…` named nothing. A larger picture, a store badge
  or a slogan under a logo, takes up to 32, in a link or not. The
  boxes round it that show no word and are narrower than its name were
  sized for the picture, a link of 32 px or a cell of 100 px, and widen to
  the name; a picture a share of such a box wide takes the name's width
  too. After layout, a box of fixed width that a grown label still spills
  past, a table sized for its row of icons, loses that width, and the
  document is laid out again. A grown label that spills after that goes
  back to the picture's width, with every grown one in its table, and one
  past the pane takes every grown label back: the tables before it pushed
  it there. The document is then laid out once more.
- The icons of one table often start their names with the same words,
  `Kraken on Facebook`, `Kraken on X`: six of them had no room, and each
  cut to its own width read `Kra…`. The leading words all the names but
  one share go, where the table has three icons or more and every name
  has more after them (`shared_prefix.cpp`).
- An `alt` loses the noun at its start or end that only calls it a picture
  (`icon`, `image`, `img`, `logo`, `picture`, `photo`, `banner`,
  `illustration`): `Messaging icon` names `Messaging` and `icon star rating`
  names `star rating`, and `Image of the lobby` names `the lobby`. When
  `alt` is empty, `title` and `aria-label` (on the image or its sole link)
  stand in for it. With nothing left but an article,
  as in `Some Image` or `Logo`, the image has no `alt`. `Ann Lee's profile
  picture` names `Ann Lee`, which the text beside a portrait says already.
  Duplicate checks against nearby text, captions and titles compare case-
  insensitively. Click-tracking redirect domains (`sendgrid.net`,
  `awstrack.me`, etc.) read as `[link]` rather than naming the mailer. One
  word with a `_` is the file's name: it goes, and a link's own picture keeps
  its words, an icon the first (`github_original_white` reads `github`).
- Images are never fetched: remote ones are a tracking risk and add little to
  reading. Before layout each image either goes (`display: none`) or becomes
  a label one row high, its `alt` cut with `…` to the image's declared width.
  An empty box would only push the text apart: a 600×300 banner was 19 blank
  rows, a 24 px status icon a second row per table row. An image goes when:
  - it is under one column wide or 2 px high (a tracking pixel or spacer);
  - it has no `alt`, unless it is all a link shows, which keeps a label so
    Hint mode can still open it: the words of the last path segment made of
    lowercase words (`/e/watch-party-tickets-2004` reads `[watch party
    tickets]`), or else the host's domain without its subdomain, as a
    tracking redirect's path names nothing (`[revolut.com]`); a link to
    `#` opens nothing, and its picture goes;
  - it is an icon, no side over 64 px, beside other text: it decorates that
    text, and its `alt` rarely fits its box (`GitHub` in 32 px read `GitH`).
    One inline between two runs of words, with an `alt` of a word or two,
    is a word of the sentence and keeps it: `Sent with from Berlin` lost
    its `love`, and a payment its card's `Visa`;
  - its `alt` is already in the nearest text around it, within its table row
    and under 200 bytes, as an avatar's caption or a status icon's job name
    is (`Appfire` beside `Appfire · Sofia` read `Appfir Appfire`);
  - its `alt` is all the words before it or after it say, at any level up
    to its table: a card's caption in the row under its picture;
  - the words just before it in reading order end with its `alt`, or the
    words just after start with it, whatever boxes hold them: a fluid
    layout put an arrow's `learn more` and its link `Learn more` in two
    columns, and they read `lea… Learn more` (`mail_words.cpp`). This
    changed 8 of 572 cached mails;
  - its `alt` is one lowercase word and a link shows more than it: `dots`,
    `car`, `flag` are the names of files, stray words beside the text;

  - it has no `alt`, is all a link shows and a link with words opens the
    same page (the href before its query, where mail tags where in the mail
    a link sits), or the next words in the mail are a link's: a product's
    picture beside its title, a banner over its button. One with an `alt`
    keeps it: a shop's logo titles its offer, and a banner's alt tells it;
  - its `alt` is 16 columns or more and the mail shows it as text anywhere:
    a card's title under its picture, however far the markup puts it;
  - its `alt` is six words or more: written for a screen reader, it
    describes a photo (`An audience sits in a dark auditorium…`) rather
    than names it. One that is all its link shows is named by the link. A
    mail with several, holding more words than its text, is drawn whole as
    pictures and keeps them: a launch mail showed only its footer.
    This changed 3 of 548 cached mails;
  - it lies before the mail's first words or after its last, with an `alt`
    of three words or fewer: the sender's logo, which says only who sent
    the mail. A mail of pictures alone keeps them.

  A box with pictures and no words was sized for them: its
  height and min-height go, or a product photo's cell stood twelve rows
  high. A space beside the picture sits on its label's row and sizes
  nothing: counted as text, it kept an event's cover 13 rows high round
  its one-word label. This changed 51 of 911 cached mails. A spacer
  image (no `alt`, no link, under 12 px on
  a side) keeps its box's gap. One larger is a picture: a banner cut in
  slices kept a cell's height for each, and a list's icon its column, the
  words of every card standing three columns right of their title. This
  changed 189 of 911 cached mails, by a few blank rows or columns. A
  box with words over a background image was sized for that image too,
  and so were the boxes inside it: they all lose their height and
  min-height, or a hero of `height="900"` stood 37 rows of fill under its
  three lines. This changed 14 of 911 cached mails.

  The outermost box round a gone picture that shows nothing else, no word
  and no label, goes too: its padding and fill framed only the picture, and
  a purple hero stood as an empty frame four rows high. A cell stays, or its
  row's columns would shift, and so does a row of a table with `rowspan`.
  A column whose cells below the header all show nothing goes whole, with
  its header, in a table without spans: the status icons of a CI report
  repeat each job's name. A text header over a single row may caption it
  instead, so it needs two such rows; a border that ruled the column off
  its neighbour at the table's edge goes with it. Beside a row that spans
  columns the column cannot go, and its empty cells keep two columns of
  their width as a gutter: a card's words stood half a pane from its left.
  This changed 6 of 548 cached mails.

  A box in the last third of the mail's words that shows no word and
  three or more icons, each a link to a page of its own, is the bar of
  networks a sender is on (`icon_bars.cpp`): `Instagram LinkedIn X YT`
  over the footer only spoke of the sender, and it goes. Higher up, such
  a row is the mail's own: the companies whose people found a profile.
  This changed 96 of 911 cached mails. The block right before the bar goes
  with it when it is its caption, one line of up to 40 cells that ends in a
  colon and holds no link: `Connect with us:` stood over nothing. So does
  the caption of a bar whose icons all went before, for want of a name or
  after the mail's last words, while the bar keeps the gap it stands for.
  This changed 5 of 1287 cached mails.

  Each label gets a `src` of its own, since mail reuses one icon file under
  many `alt`s. A percentage width stays, so a long `alt` cannot widen its
  table past the pane.

- A button is the innermost box round one line of at most 40 columns, all
  of it a link's, with a fill that is not page-light, or with a border on
  every side and no such fill; a bordered cell counts only as the one cell
  of its table, since in a table of several it is data that holds a link,
  or as the one cell of its row in a table where no other cell is ruled:
  a card's outlined button under its text stood as a frame four rows high.
  It loses its vertical padding, height and borders: padding was rows of
  fill, and a slab three rows high read as no button. So do the boxes round
  it in its own fill that show nothing else, and the height of transparent
  wrappers (`<table>`, `<tr>`) round it: a cell or table of `height: 50px`
  stood as a slab round the label. One with a border
  alone takes the border's colour as its fill, or its label's where the
  border is page-light, or mid grey. After the draw every button gets one
  shape: its label in bold with no underline, on two cells of fill at each
  side, whatever width the mail gave it; a box round it in the same fill
  is cut back with it, and the fill is let out only over blank cells. A
  page-light button gives way to the terminal, and the frame round its
  rows (below) is its shape. On 539 cached mails 52 framed buttons became
  fills, and 440 of 570 short fills have exactly that shape; the rest are
  badges and cells that are no links. A button of one row whose box was
  rounded ends in the half circles `` `` of its fill where the font has
  Nerd Font glyphs (`Outline::Cap`): 194 of 473 cached mails have one.
  litehtml computes no styles of a word's own box, so its fill reads as
  opaque black: a word counts as unfilled (`fill_of`), or a label of one
  word, `Save`, stood in a filled box and kept its frame or slab. Counting
  it so changed 53 of 572 cached mails, each a one-word button. A row or
  block inside a button that shows nothing, a space even, goes: a table
  built as a button pads its label with rows of `&nbsp;` in the label's
  font, each a row of fill. This changed 3 of 572 cached mails. A page-light
  fill on the link inside an outlined box is no fill further in: counted
  as one, it kept the box a frame up to seven rows high. It goes, or it
  lay over the fill the box takes from its border. This changed 25 of 548
  cached mails. A box that held a picture wider than
  an icon, 64 px, is no button: a header band round a logo and the
  account's name, a link, was cut back to a slab round the name once the
  logo went.
  A flex row stretches its items to the height of the highest, and a table
  row its cells, and no property of the button says so: after the draw the
  rows of its box over and under its label give up their fill. On 1283
  cached mails 1 had such a button, two of them. The other fills of two to
  four rows with words in them, 45, keep their rows: 28 are cards, one link
  round several lines, 8 are labels that wrap in a column narrower than
  they are, and the rest are badges and yellow boxes, light enough to give
  way to the terminal.
- A button stands off the words right over and under it by a blank row
  (`button_gaps.cpp`): the room its padding gave went with its rows of
  fill, and the label touched the words. It is measured after the layout,
  so a button that stands apart already gets nothing. What stands beside
  the button in its row moves with it, so a row of buttons stays a row.
  Words the mail did not break off are lines of the button's paragraph and
  stay. So does the next line of a card: words in the same fill, or a cell
  of the same link, a count over its unit. A fill on words in their line
  with no padding over or under them had no room to keep. At 119 columns
  the mails with a button touching words went from 37 to 9 of 1283 cached
  ones, and the two rules changed 62 of 1615.
- A filled box at most 48 px wide holding a mark of up to three cells and
  no link, as the 1, 2, 3 of a mail's steps, is a badge: it loses its fill,
  which read as a block of colour three cells by two, and a mark set in a
  page-light colour takes the fill's. On 563 cached mails 5 had one, every
  one a step number or a tick.
- A filled box holding an `h1`, at most two lines of a 600 px mail (150
  cells), no link and no shown picture, in a colour no other box outside it
  fills, is a cover band its logo and pictures left: it loses its fill,
  borders, vertical padding, height and the vertical margins inside it, and
  its title stands as bold lines. A colour other boxes share is a section
  built of many boxes, or one of the mail's cards.
- A floated `td` or `th` stays a cell, its words unwrapped, and one floated
  right is set right, a column off the cell before. A browser makes it a block
  out of its row; litehtml laid that block over the row's first glyph, and
  `Distance` read `istance`. A space is never drawn over a glyph: the one
  between two floated tables hid the first letter of the first. A floated cell
  a mobile style sets 100% wide is a column stacked under the one before, a
  block: kept in its row, its words stood one a line in ten columns. This
  changed 7 of 911 cached mails. A cell a mobile style shows as a table group,
  to reorder stacked cells, is a block: litehtml drew its words over each
  other.
- An inline-block holding blocks is a column of a fluid layout and aligns
  to the top: on the baseline the columns' bottoms line up, which only
  images of one height kept level.
- An inline-block or a float of set width, in per cent or px, is a column of
  a fluid layout, unless it is a link or a span that holds no block: that is
  a button in a line of words. A column a gone picture left showing nothing
  leaves its row, and the columns left share its width in proportion to
  their own (`emptied_fluid_columns.cpp`). One left alone is a block of the
  full width: its words stood in half the pane, right or centre of it. A
  column that shows nothing and never held a picture, an image or a
  background, is the mail's own gutter and stays.
- The space between two such columns takes no cell, since a cell is twice as
  wide as a browser's space: three blocks of 183 px in 560 px wrapped
  (`fluid_rows.cpp`). Where no padding parts them, the first keeps a column
  of its own width clear. Whole cells of padding and border can make a row
  sized in px wider than its box, and that comes out of its last column.
  Columns in per cent that wrap in a browser over the spaces wrap here, and
  so does a row with a word longer than its column.

- Text alignment gives way where one-cell glyphs make it hard to read.
  Justified text is set left: its lines were padded with whole cells. So is
  centred text in a list item, which stood apart from its marker, and in
  a table row of two cells whose first shows one glyph that is no letter
  or digit: a list built of cells, each item half a pane from its bullet. After
  layout, a centred block whose own words wrap onto three lines or more,
  not counting the breaks the mail put in, is a paragraph and is set left,
  and the layout runs again (`alignment.cpp`): a title, a button and an
  address stay centred. This changed 117 of 539 cached mails.
- A centred block of words that wraps onto two lines breaks evenly
  (`even_lines.cpp`): the second was whatever did not fit, often one short
  word alone. It is padded to the least width that holds it in two lines. The
  breaks the mail put in stay, and so does a menu, links parted by `|`,
  `•` or `·`. Its lines are given less room, and the box
  keeps its width (`line_inset` in `vendor/`): padding asked its table for a
  wider column, and the words beside it wrapped anew. It is the last change to
  a layout, and what chooses among the tries below, the columns and the words
  a layout shows, is read before it. A block that grew by a row gets its room
  back, alone. This changed 421, 358 and 323 of 1287 cached mails at 40, 74
  and 120 columns, and the height of none.
- Text set right is set left where nothing else shows in its row: it stood
  right of a picture, now gone. A price beside its item stays, whether cells,
  floats, inline-blocks or flex make the row, and so do the words right under
  a column set right, a total, unless they had a picture, as a card has. So
  does Hebrew or Arabic, which starts there.
- `address`, `main`, `details`, `summary`, `dialog` and `search` are blocks,
  as in a browser; litehtml's sheet leaves them inline, and an order's
  address stood on the row of its title. The rule is added to that sheet and
  not to the user one, which would show an address the mail hides. No italic
  comes with it, as it would in a browser: here italic marks emphasis.
- A table does not inherit the alignment an `align` attribute or `<center>`
  set round it, as in Blink, which maps them to `-webkit-` values a table
  resets; one a style sets, it does. Under `<td align="center">`, a
  receipt's rows stood centred. This changed 67 of 473 cached mails.
  The table itself, or a block of set width, stands centred under such an
  `align=center` or `<center>`, on its parent or further up, as in Blink
  (`alignment.cpp`): under `<tr align="center">`, Google's security alert
  stood at the pane's left. `align=right` moves no block: a price under a
  picture met the next column's title. This changed 27 of 378 cached mails.
- Two table cells with words side by side get a column between them where
  their padding, borders and spacing give less: in 600 px the table spread
  them, and in the pane `Support` met `Unsubscribe`. The digits of a
  `<sup>` are drawn raised, and their cell takes no column: cents read
  `58⁴⁶ €`, not `5846 €`, a price a hundred times too high. These changed
  61 of 473 cached mails. A float as wide as its words, with text flowing
  beside it, gets a column of margin on that side (`float_gaps.cpp`): a
  line that just fits ended at the float's first glyph. A float of set
  width is a column of the layout and keeps its fit.
- A fill that shows no word, under 24 px high and as wide in px, is a
  swatch: a legend's colour, a status dot, a marker (`swatches.cpp`). It is
  two columns by one row, a square where a cell is half as wide as high:
  14 px came to one column or two by where it fell, and one column is a
  bar. It keeps that width in a mail loosened to fit, where a square with
  no word in it showed nothing at all, and it stands a column off the
  words of the cell on either side, as a cell with words does: a report's
  colours touched its project names. Where the swatch is the cell itself
  the column is the next cell's, or it would be filled too. A higher
  square falls on cells as one by its px. This changed 10 of 634 cached
  mails. A ring or box of a swatch's size with no words and a border
  on every side marks a step of a timeline: its border drew a frame two
  rows high round nothing, and it is a swatch in the border's colour.
  This changed 6 of 911 cached mails.

Postal changes litehtml in a few places, all recorded in
`vendor/litehtml/VENDORED.md`. `document::rebuild_render_tree` is public: the
boxes are built from the computed styles inside `createFromString`, before the
snap, and must be built again after it. A `rowspan` ends at the table's last
row: one past it gave the row no height, and a footer was drawn over the text
above it. And `text-align` has Blink's `-webkit-` values, which a table does
not inherit, `el_text::set_text` lets a word be replaced after parsing, and
`el_image::set_image` shows a label in an image's box. And a `nowrap` span's words are one in
the least width of the box they sit in, as in a browser. And the XML encoding
sniff checks its bounds before it reads and fails on an unclosed quote. And
what static analysers flag, for the CASA scan, is silenced at its cause where
there is one. And `vh` and `vmin` are 0, `vmax` is `vw`: a mail has no screen
height, and `min-height: 100vh` took the 1000 rows media queries are told.

litehtml reads some properties that a browser honours and a grid of cells
cannot: `table-layout: fixed` gave a column of 30 px four cells and cut its
words, `word-break` and `overflow-wrap` cut words anywhere, `text-overflow`
hid the end of a line the pane had rows for, and `direction` moved the words
of a line that the terminal orders itself. They keep their initial values. An
image sized by a share of its cell gives the cell its label's width, where a
browser would let it shrink to nothing. An image with a least width may shrink
to it, so the mail's own goes: `img { min-width: 0 }` cut the labels.

In a table laid out with separate borders, as every one is here, a row draws
no border: `row_borders.cpp` gives a collapsed table's to the cells, the
bottom one to those that end in the row, and a row keeps none of its own.
Stacked, the cells of a row keep one rule between them. A column
`cell_gaps.cpp` puts between two cells comes out of a width in px, which is
that of the content alone. And an inline box aligned to the top or the bottom
of its line stands on the baseline: its lines were drawn over each other.

litehtml draws form controls since 9e829c8e: a field and a button in a frame,
`▾` on a list to choose from, `✓` in a box that is ticked. `form_controls.cpp`
keeps a list to 8 rows and a field to the width of its box, whatever their
`size` says. A `<textarea>` is laid out as a plain box as high as its
words: the control scrolls to its last lines, and `rows=40` left 40 rows.

Moving litehtml from 69254c75 to 9e829c8e, with these rules, changed 544 of
1254 cached mails at 74 columns, and every one fits as before.

### A mail too wide for the pane

Mail is made for 600 px and fixes its widths. A layout that draws a glyph
past the last column is laid out a second time, from the HTML again:

- a word over 16 cells is parsed in pieces a line may break between, after
  a mark of an address (`/ ? & = . _ - : , ; @ % + #`) once a piece is 8
  cells, and anywhere at 24: a long address set the least width of its
  column, and `overflow-wrap` would cut it at any letter;
- a line may break where two elements meet with no space, as between the
  spans of highlighted code;
- every `min-width` and every width in px goes, an image's apart, which
  cuts its label; `nowrap` wraps and `pre` becomes `pre-wrap`;
- if text or a side of a box is still lost, each table round a box that ends
  past the pane becomes blocks, one cell under another, and the layout runs
  once more. Each cell of a row takes the first cell's alignment: three store
  badges set left, centre and right stood as a staircase. This changed 13 of
  911 cached mails at 40 columns. The height of a row or a cell is its least
  one, so it becomes the block's `min-height`: kept as its height, it laid
  the next cell over words that did not fit in it;
- and if it still is, a cell may be narrower than the label of its image,
  which is cut.

A mail that loses only the side of a box past the pane, a table of 598 px
with a border, is laid out again the same way.

Only a mail that loses text after that shows in the text View. The clip
given to litehtml's draw is as wide as the document: it skips a box wholly
outside the clip, so text there was never drawn and never counted as lost.

On 539 cached mails this left 4 of 73 not fitting at 74 columns, long reply
chains quoted many levels deep, and 33 at 40 columns.

A `<blockquote>` nested deeper than four levels stands at the fourth's
indent: its margin, padding and left border go. A reply chain quotes
each mail a level deeper, three columns each, and at seventeen levels
the oldest words stood in a column half the pane or lost past it. This
changed 35 of 911 cached mails and left none of them not fitting, at 74
columns or at 40.

### A mail set for a phone

Media queries are answered with the pane's width, so a narrow pane gets
the mail's mobile layout, which stacks its columns. A pane just under the
breakpoint, 74 columns against 600 px, gets styles made for a phone a
third as wide, `width: 320px !important`, and the mail stood in a column
half the pane. In a pane of 640 px or less, a layout whose glyphs span
under two thirds of the columns is laid out again as on a screen of 1024
px, and that one is kept when it fits and spans more. A desktop layout
that spills is loosened as above before it is judged: a 700 px one
lost to a column of 375 px. In such a pane the desktop layout is kept
too when it shows every word the phone one does and a word or two
more: a phone's styles hide a step's title its picture tells, or a link
of the menu. Words two columns glue together are not the same words, so
a desktop layout worse than the phone's is not taken. This costs a
second layout of every mail in such a pane, about 10 ms of CPU a mail,
and changed 15 of 911 cached mails.

On 267 cached mails at 74 columns, these rules, the rows as high as their
cells and the names of pictures changed 52, left one not fitting, as
before, and brought back the words two mails had lost.

### A process of its own

`postal __lay-out spare` reads the cols, two little-endian bytes, then the
HTML on stdin and writes the grid on stdout (`src/render/cell_grid.rs` has the
format); the render thread runs one per Preview and kills it after 5 s. Two
reasons:

- **Memory.** litehtml holds about 0.8 KB per byte of HTML while a document
  lives (one element per word, each over 3 KB), and the allocator keeps the
  pages after it is freed. In process, one 95 KB newsletter left the footprint
  27–44 MB higher, a 400 KB one up to 100 MB, against the 30 MB of ADR 0001.
  An exited process hands all of it back.
- **Hostile input.** Mail is untrusted, and litehtml is C++. A crash ends the
  layout process only; the Preview falls back to the text View.
- **A limit on memory.** The five seconds a layout may take were enough for
  550 KB of nested `<div>` to hold over 2 GB. A thread of the layout process
  (`memory_limit.rs`) watches its peak while it lays a mail out and ends it
  512 MB up; the Preview falls back to the text View. The largest cached
  mails take under 100 MB. It counts gumbo, litehtml and Rust alike: a cap in
  `operator new` missed gumbo, and `RLIMIT_AS` is not enforced on macOS.
- **A limit on depth in the text View.** It runs in Postal itself, and its
  pass over the DOM calls itself once a level: a 25 KB mail of 5,000 nested
  `<div>` ran the render thread out of stack, which ended Postal. The DOM is
  kept 512 levels deep, as in Blink, with only the words of what is deeper
  (`html_preview/nesting.rs`). The deepest of 1,099 cached mails nests under
  130 levels. The parse before it has no limit of its own.

**One is kept waiting** (`src/render/spare_process.rs`). On 934 cached mails
at 74 columns a layout took 22 ms at the median in a process started for it
and 14 ms in one already waiting, with the same grid. Each layout takes the
waiting process and, once the HTML is handed over, starts the next; none is
started at launch, so a user of plain text alone never has one. A process
still lays out one mail and exits, so both reasons above hold. Waiting, it
has a footprint of 3 MB, and it ends when its stdin closes, however Postal
exits.

### Colours

Mail colours assume a white page. Postal asks the terminal for its background
with OSC 11 at start (DA1 behind it, so a terminal that does not answer costs
no wait), takes a dark one when there is no answer, and moves the mail onto it
(`src/render/mail_colours.rs`): a background lighter than 0.6 luminance is the
page and becomes the terminal's own; a grey section too close to the
terminal's background becomes the terminal's too, or it would be moved into a
grey slab, while a coloured one, or a box small enough to be a control, moves
away from it, so a dark button stays visible on a dark terminal; text on a
fill left in place moves until it reads (WCAG 4.5:1), and on the fill of a
button or a badge it is white wherever white has 2.5:1, as brands label one
button in black and the next in white; a grey border on the terminal's
background is drawn dim like Postal's own.

Text on the terminal's background has a role instead of the mail's colour
(`src/render/palette.rs`, applied by `src/render/looks.rs`), so every mail
reads in the same ink:

- A grey, channels under 40 apart, is ordinary text and takes the
  terminal's fg when it is set off from what the mail put under it as well
  as the mail's most used grey is, or 7:1 if that is less. A mail set whole
  in `#666` means it as ink; muted, its body would be hard to read. A white
  title on a dark band whose fill went is ink too.
- What a grey lies on bounds that contrast: white is 4.2:1 on `#6e7e90` and
  black 5.0:1, so nothing on it could be ink, and the headline card of a mail
  was drawn as its footer is. A grey is ink too at 0.95 of the contrast of
  white, or of black for one darker than the fill, and of 1.6:1 at least, as
  text in the colour of the page is hidden. `#cccccc` on that fill stays
  muted. This changed about 57 of 1287 cached mails.
- A grey less set off than that is secondary text, drawn muted.
- A colour too dark on a light page to tell from black is ink.
- Any other colour is drawn as the shade the mail uses most among those
  within 30° of its hue, moved until it reads: links, titles and prices in
  three blues are one blue, and a red beside them stays red.

On 539 cached mails this cut the cells of coloured text to a quarter, and
the text colours of a mail from 2 to 1 at the median, from 5 to 3 at the
ninth decile. The layout marks a background from a box four
rows high or half the pane wide as a section. It reads the page and grey
thresholds too, so they are part of the grid's format in `cpp/cell_grid.h`
and `src/render/cell_grid.rs`. `NO_COLOR` keeps the layout and drops every
colour. No 256- or 16-colour fallback: the target is a 24-bit terminal.

### Frames for section fills

A section's fill is a slab of colour its text has to be moved against, and it
reads differently on a light and a dark terminal. After layout, the fill of a
section goes and a frame in its colour is drawn round it, so the text sits on
the terminal's own background (`src/render/outlines.rs`,
`src/render/region.rs`). The pass works on the grid, so the layout, and what
fits the pane, does not change.

- A section fill is one not page-light, or a page-light one at least 10
  apart in some channel from the page: the colour most of the pane's two
  side columns lie on, white where the mail sets none. Cards fill the
  middle and may outnumber the page there. A light card laid on the page
  gave way to the terminal with it, and a mail's cards ran together.
- Section cells of one colour that touch are one region with one frame,
  however many boxes made them: mail builds a block out of many cells.
- The frame is drawn in the blank cells along the region's edge. An edge
  with text on it moves one cell out, where every cell there is blank and
  has no fill; the border round the whole mail prints as blanks and counts
  as such. A blank corner between two moved edges goes with them. Where text
  or the end of the grid holds a level edge, the grid gets a blank row for it
  (`src/render/room.rs`), unless words or a control beside the section run on
  through that row. An upright one at the side of the pane gets a column, in
  place of a blank one elsewhere. Text over one side leaves a gap in it.
  Where a level edge still cannot be drawn, or text stands over both sides of
  a row, there is no frame: it is closed, or it is not drawn.
- A region as wide as the pane and four fifths of the mail high is the page
  of a dark mail: its fill goes and it gets no frame. So does one 24 rows
  high and three fifths of the mail, the card the mail is written on: no
  screen shows such a frame whole, so it was two bars down the sides of
  every line, round the frames of the cards inside. So does one
  in the page's colour against one side of the pane, or against both when it is
  no rectangle: the page's margins round a narrower card, which a wide pane
  framed on each side, or filled where they wrap it top and bottom too.
- A region with the mail's own border along most of its edge gets no
  second one. Nor does one with a border along the whole of its left or
  right side: the bar is its shape, as a quote's is, and a frame beside it was
  a second line. A line over its top does not count: it is as often the rule
  of the block above, and cards under one lost their frame.
- A fill in the colour already under it changes nothing, however small its
  box: the cells stay a section's. A cell in the colour of its section was a
  control, and split the section in two frames with a grey bar between. A
  link alone in such a box is no button either (`cpp/buttons.cpp`), unless the
  box round it shows nothing else.
- A region with no glyph inside its bounding box loses its fill and gets
  no frame: the box of a gone picture, a gutter of the page beside a card.
- The fill stays on a control, on a region under three cells high or wide,
  which has no room for a frame, and on a region that is not a rectangle:
  that is a drawing made of fills, as the bars of a chart are.

On 819 cached mails at 74 columns this changed 191, left the count that do
not fit at 63, and cut the filled cells to a fifth. The rules for picture
links, picture boxes, buttons, fluid columns and light cards then changed
504 of them, left 63 not fitting, and cut the `[link]` labels from 462 to
192. Dropping the boxes and columns a gone picture leaves empty then
changed 247 of them, left 63 not fitting, and lost no word but the `Status`
header of CI reports. Naming picture links by their address changed 93,
and left 10 `[link]` labels, on links with no http address. Cover bands
changed 7. Blanking the box round the whole mail changed 8 at 74 columns and
10 at 120, and left the count that do not fit at 78 and 18.

Deciding a section by the size of the merged region, not of each box, was
tried: it framed chart bars and footer gutters and improved nothing.

### Lines that meet

The frames of fills then stand beside the borders the mail draws, and a pass
over the rows takes both alike (`src/render/drawing.rs`): a frame is a closed
rectangle, and a rule parts two blocks of words.

- A box drawn with both uprights and no level edge at an end gets one there,
  where no box goes on from it in the same columns: mail closes such a card
  with a coloured band, or with the next table. This is done on the grid
  (`cpp/borders.cpp`), where the boxes are known. With text or a border on
  both rows the edge could take, the box stays open.
- Two frames one right under the other, their sides within one column of each
  other, take the same columns and share one edge, `├───┤`, with no blank
  rows round it (`src/render/stacked_frames.rs`): a card is built of a header,
  a body and a footer box, and 4 px of difference is a column here.
- A rule with no words between it and the edge of a frame, another rule or the
  mail's first or last row goes (`src/render/rules.rs`). It parted a block
  from one the mail does not have, or from a logo that went. Words count as
  far as the sides of the frame round the rule: a short line under a title
  parts it from the button in the middle too. A rule that other lines cross,
  or go on right beside, is a data table's and stays, as does one with words
  on its row.
- A rule from one side of a frame to the other joins both, `├───┤`.
- A frame with one round corner has four (`src/render/corners.rs`).

On 1274 cached mails and 9 fixtures at 119 columns this changed 379, lost no
word, and cut the open frames from 87 in 73 mails to none, the rules against
an edge from 343 in 226 to none, and the rules with no joint from 27 in 23 to
none. At 74 columns it changed 369, and cut the open frames from 136 in 94
mails to 6 in 3, boxes with no room for their edge, and the rules against an
edge from 353 in 223 to 1.

### Blank rows

Mail spaces its blocks with padding, margins and empty cells, rows of nothing
each. After the frames are drawn, a run of equal rows that show only the sides
of the frames they cross becomes one (`src/render/rendered_view.rs`): one
blank row sets two blocks apart as well as five. A row with a fill left on it
stays, since those rows are a drawing. On 539 cached mails at 74 columns this
cut the rows from 41594 to 34668. A row that shows only fills 8 cells wide or
more and is the row above it again goes too: a band of colour over a heading,
or the padding of a fill, reads as one row. This changed 5 of 572.

Two cards stand one blank row apart (`cpp/row_gaps.cpp`): table rows, or
blocks in the flow, of one shape, the tags of the blocks inside them, and of
two lines or more that the mail made itself. Only the padding of their
pictures parted them. The row is inside the second card, or between two in
fills of their own. A block whose lines are broken by `<br>` alone is
prose and stays as spaced, and so does code.

The one-line rows of a list stand one under the other: 8 px over and under
each made every other row blank. A list has three rows or more of two shown
cells, a gap as high between each two, and no rule or fill but white. Uneven
gaps group its rows, a value under its label, and rows of one cell are the
paragraphs of a mail: both keep their padding, as do the top of the first
row and the bottom of the last.

On 1276 cached mails and 9 fixtures, at 40, 74 and 120 columns, stacked cells
as high as their words changed 13, 0 and 0, the columns of gone pictures 46,
50 and 51, columns that fit in px 0, 5 and 48, lone text set left 136, 149
and 162, and these gaps 36, 32 and 34. One mail does not fit at 40, as
before, and no count of broken frames grew.

A card pads its text with a blank row under the top of its frame and over the
bottom. A row that shows only the sides of frames goes when the row above it
shows only frames with a top corner among them, or the row below only frames
with a bottom corner (`src/render/frame_padding.rs`): the frame sets the card
apart already.

On 388 cached mails at 74 columns, the rules for empty regions, the mail's
card, frame padding, captions, icon names, boxes sized for pictures, file
names, bullet cells and floated cells changed 213, cut the rows from
22747 to 21921, the frames round nothing from 35 to 11, all borders the
mail drew itself, and the names cut to five letters or fewer from 195 to
77. One mail still does not fit, as before.

### The footer

Every mail ends the same way, an unsubscribe link, an address, a copyright
line, in as many styles as there are senders. The rows are drawn muted, in the
terminal's own colours with no fill, and stay links (`src/render/footer.rs`).

The footer starts at the first row, in the last third of the mail or its
last 8 rows, that shows `©`, `unsubscribe`, `copyright`, `all rights
reserved` or their Russian equivalents, or links to an address with `unsub`
or `optout` in it. The rows
of its block above it, back to a blank row, go with it, unless the block
starts above that last third: then it is the body, with the line in it.

387 of 539 cached mails have one, a median 15% of their rows.

### Font size

Every glyph is one cell, so a font's size shows only as two marks, told
against the body's size: the one most of the mail's letters of 13 px or
more are set in, as legal lines can outnumber the body's
(`cpp/font_sizes.cpp`).

- Text at 0.85 of the body's size or less is small. Under the last row of
  the body's words that are no link, from the next block a blank row sets
  off, it is the small print and is drawn muted, as the footer is: legal
  lines, a registered office. Above that row it is a caption or a card's
  copy and reads as the body, and a mail with under three rows of the
  body's words has none. This changed 163 of 473 cached mails.
- Text at 1.4 times the body's size and 18 px or more, in no colour of the
  mail's own, is a heading and takes the style of Postal's own titles. This
  changed 241 of 473 cached mails.
- So are one or two rows of words of 18 px or more at 1.4 times the size of
  the words right under them, whatever size the body is taken to be. Over a
  body of 12 px the titles were the only text of 13 px or more, and were
  taken for the body. The rows hold no other words of their column, and the
  words under them share columns with them: a word set large in a line and a
  sum at the end of a row are no headings. This changed 114, 128 and 131 of
  1287 cached mails at 40, 74 and 120 columns.

### Every fix is a rule for all mail

Mail comes from any sender, in any markup, so the engine knows no sender.
A fix starts from the mail that showed the breakage, cut down to the least
HTML that still shows it, and changes the general rule that broke: a
property, a box, a pass of the container. No rule names a sender, a domain,
a class name or a phrase of one mail. The footer's words are no
exception: every footer says them.

`make rendered-diff` lays out every cached mail at 40, 74 and 120 columns
with the binary of `main` and with the working tree, and lists the mails
whose grids or final rows differ. The final rows are what the Preview draws
of a grid: section fills made frames, text colours made roles, blank rows
merged, the footer muted. `postal __lay-out final <cols>` prints them as text,
and `roles` in place of `final` marks each run as `[muted|run]`; both draw for
a black terminal with plain icons, through the code the TUI uses. A change's
summary says `final` where the grids are alike.

For both binaries it also counts the mails that do not fit and what is drawn
broken (`scripts/broken_frames.py`):

- a frame open at an end: a level edge with a side that meets no corner of
  another;
- a rule against an edge: its nearest row with anything on it is a frame's
  edge, another rule or the end of the mail;
- a rule that meets a frame's sides with no joint.

A baseline older than `final` compares by its grid alone, and only its mails
that do not fit are counted.

A change is kept when each mail it lists reads better and no count grows; the
counts it moved go in this ADR. On 1274 cached mails and 9 fixtures at 119
columns the first counts are 87 open frames in 73 mails, 343 rules against an
edge in 226 and 27 rules with no joint in 23.

## Measurements

Release build, Apple M2 Max, 76 columns, median of 10, spawn included (about
7 ms of it):

| Mail | HTML | Laid out |
|---|---|---|
| Bank statement fixture | 2 KB | 8 ms |
| Real newsletter | 95 KB | 43 ms |
| Synthetic newsletter | 391 KB | 171 ms |

A mail that does not fit is parsed and laid out twice, and one with a
centred paragraph is laid out twice, as is one whose cards or lists
`row_gaps.cpp` spaces, which came after these figures: over 539 cached
mails the second passes added 8% to the total, left the median at 15 ms
and moved the ninth decile from 45 to 59 ms. The slowest mail to gain,
55 KB, went from 77 to 146 ms.

All of it runs on the render thread, behind the placeholder, once per
(Message, width, View); drawing a laid out Preview allocates nothing. The
binary grows by 2.0 MB, a clean build by about 8 s of C++ on 12 cores, and
building needs a C++17 compiler.

## Considered options

- **blitz** (pure Rust: stylo, taffy, parley). Faster to parse and a quarter
  of the memory, but 164 crates, 13 MB of binary, 43 s of clean build, rustc
  1.91 above the MSRV, and the cell metrics only by rewriting computed font
  sizes behind the cascade's back, which any restyle undoes. It is pre-1.0,
  and Postal would lean on its internals: a port on every release.
- **litehtml in process.** Simplest, and 7 ms faster, but it breaks the RSS
  budget and lets a parser crash take the whole client down.
- **A dedicated malloc zone for litehtml, freed after each document.**
  litehtml interns names in a global table that grows during parsing, so
  freeing the zone would leave that table dangling.
