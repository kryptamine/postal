//! HTML laid out on the terminal cell grid, and the bytes it crosses from
//! the layout process in. See docs/adr/0006-rendered-view-engine.md.

use crate::render::{frame_glyphs, goes_on::GoesOn, rgb::Rgb};

pub const BOLD: u32 = 1;
pub const ITALIC: u32 = 2;
pub const UNDERLINE: u32 = 4;
pub const TEXT: u32 = 8;
/// A cell after the first of a wide glyph, which prints nothing.
pub const WIDE_TAIL: u32 = 16;
pub const BORDER: u32 = 32;
/// An image's alt text, drawn in its place.
pub const ALT: u32 = 64;
/// A border of the box round the whole mail, which only frames the page.
pub const PAGE_BOX: u32 = 128;
/// The small print: text set smaller than the body, under its last words.
pub const SMALL: u32 = 256;
/// The outer cell at the left or the right of a rounded button's fill.
pub const CAP_LEFT: u32 = 512;
pub const CAP_RIGHT: u32 = 1024;
/// Text set well larger than the body: a heading.
pub const TITLE: u32 = 2048;
pub const STRIKE: u32 = 4096;
/// Inline or block code (`<code>`, `<pre>`, `<kbd>`, `<samp>`).
pub const CODE: u32 = 8192;
/// The first glyph of a row that goes on from the one above.
const WRAPPED: u32 = 16384;
/// With `WRAPPED`: the break took the place of a space.
const WRAPPED_SPACE: u32 = 32768;
/// In `bg`: it comes from a section or the page, not from a control.
const BG_PANEL: u32 = 0x0200_0000;
/// In `bg`: the box filled has rounded corners.
const BG_ROUND: u32 = 0x0400_0000;
/// A background this light is the mail's page, which becomes the terminal's:
/// about `#cccccc` and up, in WCAG's linear luminance. The layout reads it too.
pub const PAGE_LUMINANCE: f32 = 0.6;
/// A colour whose channels spread less than this is a grey.
pub const GREY_SPREAD: u8 = 40;

/// One cell as `cpp/cell_grid.h` lays it out.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Cell {
    glyph: [u8; GLYPH],
    fg: u32,
    bg: u32,
    flags: u32,
    link: u32,
}

const GLYPH: usize = 32;
/// The glyph, then fg, bg, flags and link, little-endian.
const CELL_BYTES: usize = GLYPH + 4 * 4;

impl Cell {
    const BLANK: Self = Self {
        glyph: space(),
        fg: 0,
        bg: 0,
        flags: 0,
        link: 0,
    };

    /// The cell of a row put between `above` and `below`: the fill and the
    /// upright border that both have go on through it.
    fn between(above: &Self, below: &Self) -> Self {
        let bg = if above.bg == below.bg { above.bg } else { 0 };
        let through = above.has(BORDER)
            && below.has(BORDER)
            && frame_glyphs::arms(above.glyph()) & frame_glyphs::DOWN != 0
            && frame_glyphs::arms(below.glyph()) & frame_glyphs::UP != 0;
        if !through {
            return Self { bg, ..Self::BLANK };
        }

        let mut cell = Self { bg, ..*above };
        cell.redraw(frame_glyphs::piece_of(frame_glyphs::UPRIGHT));
        cell
    }

    /// A border as `glyph`, in its own colour.
    pub fn redraw(&mut self, glyph: &str) {
        self.glyph = [0; GLYPH];
        for (to, from) in self.glyph.iter_mut().zip(glyph.bytes()) {
            *to = from;
        }
    }

    /// The border `from` holds, over this cell's own fill.
    pub const fn take_line(&mut self, from: &Self) {
        *self = Self {
            bg: self.bg,
            ..*from
        };
    }

    /// Nothing but its fill is left.
    pub const fn erase(&mut self) {
        self.glyph = space();
        self.flags = 0;
    }

    pub fn glyph(&self) -> &str {
        let end = self.glyph.iter().position(|&b| b == 0).unwrap_or(GLYPH);
        std::str::from_utf8(&self.glyph[..end]).unwrap_or("\u{fffd}")
    }

    pub const fn fg(&self) -> Option<Rgb> {
        colour(self.fg)
    }

    pub const fn bg(&self) -> Option<Rgb> {
        colour(self.bg)
    }

    pub const fn panel(&self) -> bool {
        self.bg & BG_PANEL != 0
    }

    pub const fn round(&self) -> bool {
        self.bg & BG_ROUND != 0
    }

    pub const fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    /// The id of the link the cell is part of; 0 for none.
    pub const fn link(&self) -> u32 {
        self.link
    }

    /// A border of the page box shows as a blank cell on the same fill.
    pub const fn unframed(self) -> Self {
        if !self.has(PAGE_BOX) {
            return self;
        }

        Self {
            glyph: space(),
            flags: 0,
            ..self
        }
    }
}

const fn space() -> [u8; GLYPH] {
    let mut glyph = [0; GLYPH];
    glyph[0] = b' ';
    glyph
}

/// `0x01RRGGBB` when set, 0 when not.
const fn colour(packed: u32) -> Option<Rgb> {
    if packed == 0 {
        return None;
    }

    let [_, r, g, b] = packed.to_be_bytes();
    Some(Rgb { r, g, b })
}

/// A laid out document: rows of `cols` cells, and the href of each link id.
#[derive(Clone)]
pub struct CellGrid {
    cols: u16,
    cells: Vec<Cell>,
    hrefs: Vec<String>,
    /// No text fell past the last column, as it does from a table too wide.
    fits: bool,
}

impl CellGrid {
    pub const fn new(cols: u16, cells: Vec<Cell>, hrefs: Vec<String>, fits: bool) -> Self {
        Self {
            cols,
            cells,
            hrefs,
            fits,
        }
    }

    pub const fn fits(&self) -> bool {
        self.fits
    }

    pub const fn cols(&self) -> u16 {
        self.cols
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub const fn cells_mut(&mut self) -> &mut Vec<Cell> {
        &mut self.cells
    }

    /// The grid with `added[row]` blank rows before each row, and the last
    /// of `added` after them all.
    pub fn with_rows(&self, added: &[usize]) -> Self {
        let rows: Vec<&[Cell]> = self.rows().collect();
        let mut cells = Vec::with_capacity(self.cells.len());
        for (row, &count) in added.iter().enumerate() {
            let above = row.checked_sub(1).and_then(|above| rows.get(above));
            for _ in 0..count {
                match (above, rows.get(row)) {
                    (Some(above), Some(below)) => {
                        let pairs = above.iter().zip(*below);
                        cells.extend(pairs.map(|(above, below)| Cell::between(above, below)));
                    }
                    _ => cells.extend(vec![Cell::BLANK; usize::from(self.cols)]),
                }
            }

            cells.extend(rows.get(row).into_iter().copied().flatten());
        }

        Self {
            cells,
            hrefs: self.hrefs.clone(),
            ..*self
        }
    }

    /// The grid with a blank column first, or last, in place of the column
    /// `cut`: it stays as wide as the pane.
    pub fn with_column(&self, first: bool, cut: usize) -> Self {
        let mut cells = Vec::with_capacity(self.cells.len());
        for row in self.rows() {
            cells.extend(first.then_some(Cell::BLANK));
            let kept = row.iter().enumerate().filter(|&(col, _)| col != cut);
            cells.extend(kept.map(|(_, &cell)| cell));
            cells.extend((!first).then_some(Cell::BLANK));
        }

        Self {
            cells,
            hrefs: self.hrefs.clone(),
            ..*self
        }
    }

    pub fn goes_on(row: &[Cell]) -> Option<GoesOn> {
        let indent = row.iter().position(|cell| cell.has(WRAPPED))?;
        Some(GoesOn {
            spaces: usize::from(row[indent].has(WRAPPED_SPACE)),
            indent,
        })
    }

    pub fn rows(&self) -> impl Iterator<Item = &[Cell]> {
        self.cells.chunks(usize::from(self.cols.max(1)))
    }

    pub fn href(&self, link: u32) -> Option<&str> {
        let index = usize::try_from(link).ok()?.checked_sub(1)?;
        self.hrefs.get(index).map(String::as_str)
    }

    /// The cols, whether it fits, the cell count, each cell, the href count,
    /// and each href after its length, every number a little-endian `u32`.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cells.len() * CELL_BYTES + 16);
        let number = |out: &mut Vec<u8>, n: usize| {
            out.extend_from_slice(&u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
        };

        number(&mut out, usize::from(self.cols));
        number(&mut out, usize::from(self.fits));
        number(&mut out, self.cells.len());
        for cell in &self.cells {
            out.extend_from_slice(&cell.glyph);
            for field in [cell.fg, cell.bg, cell.flags, cell.link] {
                out.extend_from_slice(&field.to_le_bytes());
            }
        }

        number(&mut out, self.hrefs.len());
        for href in &self.hrefs {
            number(&mut out, href.len());
            out.extend_from_slice(href.as_bytes());
        }

        out
    }

    /// Whether it fits, each row's glyphs with the trailing blanks cut, then
    /// each href after its link id: what a diff of two layouts reads.
    pub fn text(&self) -> String {
        let fits = if self.fits { "fits" } else { "overflows" };
        let rows = self.rows().map(|row| {
            let line: String = row
                .iter()
                .filter(|cell| !cell.has(WIDE_TAIL))
                .map(|cell| match cell.glyph() {
                    "" => " ",
                    glyph => glyph,
                })
                .collect();
            line.trim_end().to_owned()
        });

        let hrefs = (1..)
            .zip(&self.hrefs)
            .map(|(id, href)| format!("[{id}] {href}"));
        let mut lines: Vec<String> = std::iter::once(fits.to_owned())
            .chain(rows)
            .chain(hrefs)
            .collect();
        lines.push(String::new());
        lines.join("\n")
    }

    /// `None` when `bytes` is not what `encode` writes.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let mut input = Input(bytes);
        let cols = u16::try_from(input.number()?).ok()?;
        let fits = input.number()? != 0;
        let count = usize::try_from(input.number()?).ok()?;
        let mut cells = Vec::with_capacity(count.min(bytes.len() / CELL_BYTES));
        for _ in 0..count {
            let glyph = input.take(GLYPH)?.try_into().ok()?;
            cells.push(Cell {
                glyph,
                fg: input.number()?,
                bg: input.number()?,
                flags: input.number()?,
                link: input.number()?,
            });
        }

        let links = input.number()?;
        let hrefs = (0..links)
            .map(|_| {
                let len = usize::try_from(input.number()?).ok()?;
                String::from_utf8(input.take(len)?.to_vec()).ok()
            })
            .collect::<Option<Vec<_>>>()?;

        input.0.is_empty().then_some(Self {
            cols,
            cells,
            hrefs,
            fits,
        })
    }
}

struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(taken)
    }

    fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
}
