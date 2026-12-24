use crate::{ui::input::keymap::Direction, ui::list::card_windows::Near};

/// Where the Message List's window is, and what holds it there.
#[derive(Clone, Copy, Default)]
pub struct ListScroll {
    top: usize,
    held: Held,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Held {
    /// The window follows the selection.
    #[default]
    BySelection,
    /// The selection may be out of sight, until it next moves.
    ByWheel,
}

impl ListScroll {
    pub const fn top(self) -> usize {
        self.top
    }

    /// The top row while the wheel holds the window.
    pub fn wheeled(self) -> Option<usize> {
        (self.held == Held::ByWheel).then_some(self.top)
    }

    /// Moves the window a card, the selection left in place.
    pub const fn wheel(&mut self, direction: Direction) {
        let top = match direction {
            Direction::Down => self.top + 1,
            Direction::Up => self.top.saturating_sub(1),
        };

        if top != self.top {
            self.top = top;
            self.held = Held::ByWheel;
        }
    }

    /// As `settle`, for `rows` of one line each, `fitting` of them shown.
    pub fn settle_lines(&mut self, (selected, rows, fitting): (usize, usize, usize)) {
        self.top = self.top.min(rows.saturating_sub(fitting));
        self.settle((selected, rows, fitting), |whole| {
            (whole + 1).saturating_sub(fitting)
        });
    }

    pub const fn follow_selection(&mut self) {
        self.held = Held::BySelection;
    }

    /// Puts the window the wheel holds at `top`, where its first row moved.
    pub const fn keep(&mut self, top: usize) {
        self.top = top;
    }

    /// Where a list of `rows` needs its cards for the next `settle`; rows
    /// gone from under the wheel leave none to read there.
    pub fn near(&mut self, selected: usize, rows: usize, screen: usize) -> Near {
        self.top = self.top.min(rows.saturating_sub(1));
        Near {
            selected,
            scrolled: self.wheeled(),
            screen,
        }
    }

    /// Brings the window in range of `rows`, `highest` telling the highest
    /// top that shows a row whole: the selected one, or the last while the
    /// wheel holds the window. It never holds a list that fits.
    pub fn settle(
        &mut self,
        (selected, rows, screen): (usize, usize, usize),
        highest: impl FnOnce(usize) -> usize,
    ) {
        if self.held == Held::BySelection {
            self.top = if selected < self.top {
                selected
            } else {
                self.top.max(highest(selected))
            };
            return;
        }

        let last = rows.saturating_sub(1);
        // The cards `highest` measures are read only near the end.
        if self.top + screen >= last {
            let end = highest(last);
            self.top = self.top.min(end);
            if end == 0 {
                self.follow_selection();
            }
        }
    }
}
