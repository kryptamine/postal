use std::ops::RangeInclusive;

use crate::{
    render::cell_grid::{self, Cell, CellGrid},
    render::frame_glyphs,
    render::rgb::{Rgb, WHITE},
    render::room::Room,
};

/// A region this short or narrow has no room for a frame.
const LEAST: usize = 3;
/// A card this high never shows whole on a screen, so its frame would be
/// two lines down the sides of the text.
const PAGE_ROWS: usize = 24;

/// A light fill this far from the page is a card laid on it; any nearer
/// only tints it.
const TINT: u8 = 10;

/// The section fill of `cell`: one dark enough not to be the page, or a
/// light one set apart from the mail's `page`.
pub fn fill(cell: &Cell, page: Rgb) -> Option<Rgb> {
    cell.bg()
        .filter(|&bg| cell.panel() && (!page_light(bg) || bg.distance(page) >= TINT))
}

/// The mail as laid out, before its frames were given rows and columns.
pub struct Page {
    /// The one most of the pane's side columns lie on, white where the mail
    /// sets none: cards fill the middle, and may outnumber the page there.
    pub colour: Rgb,
    pub rows: usize,
    /// Its first and its last column.
    pub left: usize,
    pub right: usize,
}

impl Page {
    pub fn of(grid: &CellGrid) -> Self {
        let cols = usize::from(grid.cols().max(1));
        Self {
            colour: page_colour(grid),
            rows: grid.cells().len() / cols,
            left: 0,
            right: cols - 1,
        }
    }
}

fn page_colour(grid: &CellGrid) -> Rgb {
    let sides = grid
        .rows()
        .flat_map(|row| [row.first(), row.last()])
        .flatten();
    let mut counts: Vec<(Rgb, usize)> = Vec::new();
    for cell in sides {
        let bg = cell.bg().unwrap_or(WHITE);
        match counts.iter_mut().find(|(colour, _)| *colour == bg) {
            Some((_, count)) => *count += 1,
            None => counts.push((bg, 1)),
        }
    }

    counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map_or(WHITE, |(colour, _)| colour)
}

/// The box round the cells of one section fill that touch.
pub struct Region<'a> {
    cells: &'a [Cell],
    cols: usize,
    top: usize,
    bottom: usize,
    left: usize,
    right: usize,
    colour: Rgb,
    boxed: bool,
    round: bool,
}

/// One side of a region, as indices into the cells of the grid.
struct Side {
    along: Vec<usize>,
    /// The cells right outside it; none where the grid ends.
    beyond: Vec<usize>,
}

impl<'a> Region<'a> {
    /// `members` are indices into the cells of `grid`, at least one, all
    /// filled with `colour`.
    pub fn new(grid: &'a CellGrid, members: &[usize], colour: Rgb) -> Self {
        let cols = usize::from(grid.cols().max(1));
        let row = |&i: &usize| i / cols;
        let col = |&i: &usize| i % cols;
        let top = members.iter().map(row).min().unwrap_or(0);
        let left = members.iter().map(col).min().unwrap_or(0);
        let bottom = members.iter().map(row).max().unwrap_or(0);
        let right = members.iter().map(col).max().unwrap_or(0);

        // Filled all along its sides, it is a rectangle, with or without holes.
        let (height, width) = (bottom - top + 1, right - left + 1);
        let on_side = |i: &&usize| {
            let (row, col) = (row(i), col(i));
            row == top || row == bottom || col == left || col == right
        };
        let boxed = height >= LEAST
            && width >= LEAST
            && members.iter().filter(on_side).count() == 2 * (height + width) - 4;

        Self {
            cells: grid.cells(),
            cols,
            top,
            bottom,
            left,
            right,
            colour,
            boxed,
            round: grid.cells()[top * cols + left].round(),
        }
    }

    /// A rectangle with room for a frame. Any other shape is a drawing made
    /// of fills, as the bars of a chart are, and a frame would only break it.
    pub const fn boxed(&self) -> bool {
        self.boxed
    }

    /// The mail's own page, which a frame would only box whole: as wide as
    /// the pane and four fifths of the mail high, the card a long mail is
    /// written on, or the colour of `page` round a narrower card.
    pub fn page(&self, page: &Page) -> bool {
        let rows = page.rows;
        let in_page = self.colour == page.colour;
        let height = self.bottom - self.top + 1;
        let card = height >= PAGE_ROWS && height * 5 >= rows * 3;
        card || match (self.left <= page.left, self.right >= page.right) {
            (true, true) => height * 5 >= rows * 4 || (in_page && !self.boxed),
            (true, false) | (false, true) => in_page,
            (false, false) => false,
        }
    }

    /// Nothing of the mail's shows inside its bounding box: the box a gone
    /// picture left, or a gutter of the page.
    pub fn empty(&self) -> bool {
        (self.top..=self.bottom)
            .flat_map(|row| self.level(row))
            .all(|i| !taken(&self.cells[i]))
    }

    /// Most of its edge lies against a border the mail drew itself, or its
    /// whole left or right side does: a bar down a section is its shape, as
    /// a quote's is. A line over its top is as often the rule of another.
    pub fn bordered(&self) -> bool {
        let (mut against, mut all) = (0, 0);
        let sides = self.sides();
        for side in &sides {
            let lined = |&&i: &&usize| self.cells[i].has(cell_grid::BORDER);
            all += side.along.len();
            against += side.beyond.iter().filter(lined).count();
        }

        let [_, _, before, after] = &sides;
        let barred = [before, after].into_iter().any(|side| {
            let drawn = |&i: &usize| self.cells[i].unframed().has(cell_grid::BORDER);
            !side.beyond.is_empty() && side.beyond.iter().all(drawn)
        });
        barred || against * 2 > all
    }

    /// The frame of a `boxed` region: each grid cell it is drawn in, and its
    /// glyph. Text over one side leaves a gap there; there is no frame where
    /// text holds a level edge, or stands over both sides of a row.
    pub fn frame(
        &self,
        claimed: impl Fn(usize) -> bool,
        room: &mut Room,
    ) -> Vec<(usize, &'static str)> {
        let free = |i: usize| !claimed(i) && blank(&self.cells[i]);
        let Some((rows, cols)) = self.edges(free, room) else {
            return Vec::new();
        };

        let (left, right) = (*cols.start(), *cols.end());
        let open = |row: usize, col: usize| {
            let i = row * self.cols + col;
            let inside =
                (self.top..=self.bottom).contains(&row) && (self.left..=self.right).contains(&col);
            if inside {
                !taken(&self.cells[i])
            } else {
                free(i)
            }
        };

        if rows
            .clone()
            .any(|row| !open(row, left) && !open(row, right))
        {
            return Vec::new();
        }

        let piece = |row: usize, col: usize| {
            let glyph = match (rows.start() == &row, rows.end() == &row) {
                (true, _) if col == left => "┌",
                (true, _) if col == right => "┐",
                (_, true) if col == left => "└",
                (_, true) if col == right => "┘",
                (false, false) if col == left || col == right => "│",
                (false, false) => return None,
                _ => "─",
            };

            let glyph = if self.round {
                frame_glyphs::rounded(glyph)
            } else {
                glyph
            };

            open(row, col).then_some((row * self.cols + col, glyph))
        };

        rows.clone()
            .flat_map(|row| cols.clone().map(move |col| (row, col)))
            .filter_map(|(row, col)| piece(row, col))
            .collect()
    }

    /// The rows and the columns a frame takes: an edge with text on it moves
    /// one cell out, onto `free` ones. `None` where a level one cannot. What
    /// the grid lacks for it goes to `room`.
    fn edges(
        &self,
        free: impl Fn(usize) -> bool,
        room: &mut Room,
    ) -> Option<(RangeInclusive<usize>, RangeInclusive<usize>)> {
        let [over, under, before, after] = self.sides();
        let crossed = |side: &Side| side.along.iter().any(|&i| taken(&self.cells[i]));
        let steps_out = |side: &Side| {
            crossed(side) && !side.beyond.is_empty() && side.beyond.iter().all(|&i| free(i))
        };

        room.left |= crossed(&before) && self.left == 0;
        room.right |= crossed(&after) && self.right + 1 == self.cols;
        let left = self.left - usize::from(steps_out(&before));
        let right = self.right + usize::from(steps_out(&after));

        let rows = self.cells.len() / self.cols;
        let clear =
            |row: &usize| *row < rows && (left..=right).all(|col| free(row * self.cols + col));

        let top = if crossed(&over) {
            self.top.checked_sub(1).filter(clear)
        } else {
            Some(self.top)
        };

        let bottom = if crossed(&under) {
            Some(self.bottom + 1).filter(clear)
        } else {
            Some(self.bottom)
        };

        if top.is_none() {
            room.over(self.top, left..=right);
        }

        if bottom.is_none() {
            room.under(self.bottom, left..=right);
        }

        Some((top?..=bottom?, left..=right))
    }

    /// The top, the bottom, the left and the right one.
    fn sides(&self) -> [Side; 4] {
        let rows = self.cells.len() / self.cols;
        let level = |row: usize| self.level(row).collect();
        let upright = |col: usize| self.upright(col).collect();
        let above = self.top.checked_sub(1);
        let below = Some(self.bottom + 1).filter(|&row| row < rows);
        let before = self.left.checked_sub(1);
        let after = Some(self.right + 1).filter(|&col| col < self.cols);
        [
            Side {
                along: level(self.top),
                beyond: above.map_or_else(Vec::new, level),
            },
            Side {
                along: level(self.bottom),
                beyond: below.map_or_else(Vec::new, level),
            },
            Side {
                along: upright(self.left),
                beyond: before.map_or_else(Vec::new, upright),
            },
            Side {
                along: upright(self.right),
                beyond: after.map_or_else(Vec::new, upright),
            },
        ]
    }

    /// The cells of grid row `row` as far as the region is wide.
    fn level(&self, row: usize) -> impl Iterator<Item = usize> + use<> {
        let first = row * self.cols;
        (self.left..=self.right).map(move |col| first + col)
    }

    /// The cells of grid column `col` as far as the region is high.
    fn upright(&self, col: usize) -> impl Iterator<Item = usize> + use<> {
        let cols = self.cols;
        (self.top..=self.bottom).map(move |row| row * cols + col)
    }
}

/// `cell` has a fill of its own, dark enough not to be the page.
pub fn dark(cell: &Cell) -> bool {
    cell.bg().is_some_and(|bg| !page_light(bg))
}

fn page_light(bg: Rgb) -> bool {
    bg.luminance() > cell_grid::PAGE_LUMINANCE
}

/// Nothing of the mail's shows in `cell`, not even a space of its text.
fn blank(cell: &Cell) -> bool {
    !taken(cell) && !cell.has(cell_grid::TEXT)
}

/// A frame cannot be drawn in `cell`: it shows something of the mail's.
pub fn taken(cell: &Cell) -> bool {
    let cell = cell.unframed();
    let shown = cell_grid::ALT | cell_grid::UNDERLINE | cell_grid::WIDE_TAIL | cell_grid::BORDER;
    cell.glyph() != " " || cell.has(shown)
}
