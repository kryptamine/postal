use std::ops::Range;

use crate::ui::{input::travel::Travel, list::list_scroll::ListScroll};

/// The selected row of a list of one-line rows, and its window on them.
#[derive(Default)]
pub struct Selection {
    row: usize,
    scroll: ListScroll,
}

impl Selection {
    pub const fn row(&self) -> usize {
        self.row
    }

    /// Selects `row` and brings the window back to it.
    pub const fn go_to(&mut self, row: usize) {
        self.row = row;
        self.scroll.follow_selection();
    }

    /// Selects the next of `rows`.
    pub fn down(&mut self, rows: usize) {
        self.go_to((self.row + 1).min(rows.saturating_sub(1)));
    }

    pub const fn up(&mut self) {
        self.go_to(self.row.saturating_sub(1));
    }

    /// The selected row is at `row` now, as the rows were read anew: the
    /// window stays where the wheel holds it.
    pub const fn moved(&mut self, row: usize) {
        self.row = row;
    }

    /// Moves the window, the selection left in place.
    pub const fn wheel(&mut self, travel: Travel) {
        self.scroll.wheel(travel);
    }

    /// Brings the window, `fitting` lines tall, in range of the `all` drawn;
    /// `lines` are the selected row's, a heading over it the first of them.
    pub fn settle(&mut self, lines: Range<usize>, all: usize, fitting: usize) {
        let row = lines.end.saturating_sub(1);
        self.scroll.settle_lines((row, all, fitting));
        let follows = self.scroll.wheeled().is_none();
        if follows && fitting >= lines.len() && self.scroll.top() > lines.start {
            self.scroll.keep(lines.start);
        }
    }

    /// The first line shown.
    pub const fn top(&self) -> usize {
        self.scroll.top()
    }
}
