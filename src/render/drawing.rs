use crate::{
    render::cell_grid::{self, CellGrid, GREY_SPREAD},
    render::frame_glyphs::{self, DOWN, LEVEL, UP},
    render::outlines::Outline,
    render::region,
};

/// A laid out mail with room for its frames, and what becomes of the fill
/// under each cell. The lines on it are its own frames and the mail's
/// borders alike.
pub struct Drawing {
    pub grid: CellGrid,
    pub outlines: Vec<Outline>,
}

/// A level run of pieces of lines, as columns of one row.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub row: usize,
    pub from: usize,
    pub to: usize,
}

impl Drawing {
    pub fn cols(&self) -> usize {
        usize::from(self.grid.cols().max(1))
    }

    pub fn rows(&self) -> usize {
        self.outlines.len() / self.cols()
    }

    pub fn at(&self, row: usize, col: usize) -> usize {
        row * self.cols() + col
    }

    /// The ways the line in cell `i` goes on; 0 where none is drawn.
    pub fn arms(&self, i: usize) -> u8 {
        if let Outline::Line(glyph, _) = self.outlines[i] {
            return frame_glyphs::arms(glyph);
        }

        let cell = self.grid.cells()[i].unframed();
        if cell.has(cell_grid::BORDER) {
            frame_glyphs::arms(cell.glyph())
        } else {
            0
        }
    }

    pub fn round(&self, i: usize) -> bool {
        let glyph = match self.outlines[i] {
            Outline::Line(glyph, _) => glyph,
            _ => self.grid.cells()[i].glyph(),
        };

        matches!(glyph, "╭" | "╮" | "╰" | "╯")
    }

    /// Cell `i` shows something of the mail's that is no line: a word, a
    /// label, or a fill left in place.
    pub fn shows(&self, i: usize) -> bool {
        self.filled(i) || self.worded(i)
    }

    /// Cell `i` shows something to read or look at: a grey section left in
    /// place is a background, which the terminal's own may take over.
    pub fn content(&self, i: usize) -> bool {
        let cell = &self.grid.cells()[i];
        let ground = cell.panel() && cell.bg().is_some_and(|bg| bg.chroma() < GREY_SPREAD);
        self.worded(i) || (self.filled(i) && !ground)
    }

    fn worded(&self, i: usize) -> bool {
        let cell = &self.grid.cells()[i];
        region::taken(cell) && !cell.has(cell_grid::BORDER)
    }

    fn filled(&self, i: usize) -> bool {
        self.outlines[i] == Outline::Fill && region::dark(&self.grid.cells()[i])
    }

    pub fn blank(&self, i: usize) -> bool {
        self.arms(i) == 0 && !self.shows(i)
    }

    /// The row shows nothing but the sides of frames.
    pub fn spacer(&self, row: usize) -> bool {
        (0..self.cols())
            .map(|col| self.at(row, col))
            .all(|i| self.blank(i) || self.arms(i) == frame_glyphs::UPRIGHT)
    }

    /// The line in cell `i` with `arms`, in the stroke and colour it has.
    pub fn redraw(&mut self, i: usize, arms: u8) {
        if arms == self.arms(i) {
            return;
        }

        self.put(i, frame_glyphs::piece_of(arms));
    }

    pub fn put(&mut self, i: usize, glyph: &'static str) {
        if let Outline::Line(old, _) = &mut self.outlines[i] {
            *old = glyph;
        } else {
            self.grid.cells_mut()[i].redraw(glyph);
        }
    }

    pub fn erase(&mut self, i: usize) {
        if matches!(self.outlines[i], Outline::Line(..)) {
            self.outlines[i] = Outline::Bare;
        } else {
            self.grid.cells_mut()[i].erase();
        }
    }

    /// The line in cell `from` in cell `to` too, all of the cell but its fill.
    pub fn copy(&mut self, from: usize, to: usize) {
        if let line @ Outline::Line(..) = self.outlines[from] {
            self.outlines[to] = line;
        } else {
            let line = self.grid.cells()[from];
            self.grid.cells_mut()[to].take_line(&line);
        }
    }

    /// All that cell `from` shows, in cell `to`.
    pub fn move_cell(&mut self, from: usize, to: usize) {
        self.outlines[to] = self.outlines[from];
        let cell = self.grid.cells()[from];
        self.grid.cells_mut()[to] = cell;
    }

    pub fn remove_row(&mut self, row: usize) {
        let cells = self.at(row, 0)..self.at(row + 1, 0);
        self.grid.cells_mut().drain(cells.clone());
        self.outlines.drain(cells);
    }

    /// Every level run of `row`, its joints and corners among it.
    pub fn runs(&self, row: usize) -> Vec<Run> {
        let mut runs: Vec<Run> = Vec::new();
        for col in 0..self.cols() {
            let arms = self.arms(self.at(row, col));
            if arms & LEVEL == 0 {
                continue;
            }

            match runs.last_mut() {
                Some(run)
                    if run.to + 1 == col
                        && arms & frame_glyphs::LEFT != 0
                        && self.arms(self.at(row, run.to)) & frame_glyphs::RIGHT != 0 =>
                {
                    run.to = col;
                }
                _ => runs.push(Run {
                    row,
                    from: col,
                    to: col,
                }),
            }
        }

        runs
    }

    /// The top edges of frames in `row`, or the bottom ones: runs whose two
    /// ends both turn `way`, `DOWN` or `UP`.
    pub fn edges(&self, row: usize, way: u8) -> Vec<Run> {
        let mut edges = self.runs(row);
        edges.retain(|run| {
            let ends = [run.from, run.to].map(|col| self.arms(self.at(row, col)));
            run.from < run.to && ends.iter().all(|arms| arms & (UP | DOWN) == way)
        });
        edges
    }

    /// The side of a frame that starts at the end of a level edge, from there
    /// `way` to the corner where it ends. A row where text stands over it is
    /// part of it. `None` where it ends in no corner.
    pub fn side(&self, row: usize, col: usize, way: u8) -> Option<Vec<usize>> {
        let mut side = vec![self.at(row, col)];
        let mut row = row;
        loop {
            row = if way == DOWN {
                row + 1
            } else {
                row.checked_sub(1)?
            };

            if row >= self.rows() {
                return None;
            }

            let i = self.at(row, col);
            let arms = self.arms(i);
            if arms == 0 && !self.shows(i) {
                return None;
            }

            side.push(i);
            if arms != 0 && arms & way == 0 {
                return (arms & LEVEL != 0 && arms & (UP | DOWN) != 0).then_some(side);
            }
        }
    }
}
