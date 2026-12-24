use std::ops::RangeInclusive;

use crate::{
    render::cell_grid::{self, Cell, CellGrid},
    render::frame_glyphs,
    render::region::{self, Page},
};

/// What the frames of a grid need past the cells it has: a row for a level
/// edge with text on both sides of it, a column for an upright one at the
/// side of the pane.
pub struct Room {
    cols: usize,
    /// By the row they go before: one for the frame that ends there, and one
    /// for the frame that starts there.
    rows: Vec<Lack>,
    pub left: bool,
    pub right: bool,
}

#[derive(Clone, Default)]
struct Lack {
    ending: Vec<RangeInclusive<usize>>,
    starting: Vec<RangeInclusive<usize>>,
}

impl Room {
    pub fn new(grid: &CellGrid) -> Self {
        let cols = usize::from(grid.cols().max(1));
        Self {
            cols,
            rows: vec![Lack::default(); grid.cells().len() / cols + 1],
            left: false,
            right: false,
        }
    }

    /// The frame over `cols` lacks a row before `row`, its first.
    pub fn over(&mut self, row: usize, cols: RangeInclusive<usize>) {
        self.rows[row].starting.push(cols);
    }

    /// The frame over `cols` lacks a row after `row`, its last.
    pub fn under(&mut self, row: usize, cols: RangeInclusive<usize>) {
        self.rows[row + 1].ending.push(cols);
    }

    /// `grid` with the room made, and the `page` in its new place; `None`
    /// where there is none to make.
    pub fn made(&self, grid: &CellGrid, page: &mut Page) -> Option<CellGrid> {
        let added: Vec<usize> = (0..)
            .zip(&self.rows)
            .map(|(row, lack)| {
                [&lack.ending, &lack.starting]
                    .into_iter()
                    .filter(|frames| frames.iter().any(|cols| Self::splittable(grid, row, cols)))
                    .count()
            })
            .collect();
        let mut made = (added.iter().any(|&count| count > 0)).then(|| grid.with_rows(&added));
        for (lacks, first) in [(self.left, true), (self.right, false)] {
            let from = made.as_ref().unwrap_or(grid);
            let Some(cut) = lacks.then(|| spare_column(from, self.cols)).flatten() else {
                continue;
            };

            made = Some(from.with_column(first, cut));
            if first {
                page.left += 1;
            } else {
                page.right -= 1;
            }
        }

        made
    }

    /// Nothing beside `cols` runs on from the row above `row` into it: a row
    /// put between would cut a paragraph, or a button, in two.
    fn splittable(grid: &CellGrid, row: usize, cols: &RangeInclusive<usize>) -> bool {
        let line = |row: Option<usize>| row.and_then(|row| grid.rows().nth(row));
        let (Some(above), Some(below)) = (line(row.checked_sub(1)), line(Some(row))) else {
            return true;
        };

        CellGrid::goes_on(below).is_none()
            && (above.iter().zip(below).enumerate())
                .filter(|(col, _)| !cols.contains(col))
                .all(|(_, (above, below))| !shows(above) || !shows(below))
    }
}

/// A word, or a control's fill.
fn shows(cell: &Cell) -> bool {
    let control = !cell.panel() && region::dark(cell);
    control || (region::taken(cell) && !cell.has(cell_grid::BORDER))
}

/// The last column that shows nothing a reader would miss, nor all that
/// keeps two words apart.
fn spare_column(grid: &CellGrid, cols: usize) -> Option<usize> {
    let mut spare = vec![true; cols];
    let kept = cell_grid::TEXT | cell_grid::ALT | cell_grid::UNDERLINE | cell_grid::WIDE_TAIL;
    for row in grid.rows() {
        for (col, around) in (1..).zip(row.windows(3)) {
            let [before, cell, after] = around else {
                continue;
            };

            let level = frame_glyphs::arms(cell.glyph()) == frame_glyphs::LEVEL;
            let empty = !cell.has(kept) && (cell.glyph() == " " || level);
            let fill = cell.bg() == before.bg() && cell.panel() == before.panel();
            spare[col] &= empty && fill && !(before.has(kept) && after.has(kept));
        }
    }

    (1..cols.saturating_sub(1)).rev().find(|&col| spare[col])
}
