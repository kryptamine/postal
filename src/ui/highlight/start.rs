use ratatui::layout::Position;

use crate::ui::{
    input::keymap::Direction,
    scene::{place::Place, shown::Shown},
};

/// Where a drag began.
#[derive(Clone, Copy)]
pub struct Start {
    pub place: Place,
    /// In the header over a body scrolled under it: the drag stays in the
    /// header, or it would take the rows hidden between.
    header_only: bool,
}

impl Start {
    pub const fn on(shown: &Shown<'_>, place: Place) -> Self {
        let window = &shown.window;
        Self {
            place,
            header_only: window.scrolled > 0 && place.row < window.header,
        }
    }

    /// Where the drag is with the pointer at `at`, anywhere on the screen:
    /// never past the mail, or what shows of it.
    pub fn reach(&self, shown: &Shown<'_>, at: Position) -> Place {
        let (text, window) = (shown.text, &shown.window);
        let last = usize::from(text.height.saturating_sub(1));
        let row = usize::from(at.y.saturating_sub(text.y));
        let row = row.clamp(self.first(shown).min(last), last);
        let column = at.x.saturating_sub(text.x);
        let column = usize::from(column.min(text.width.saturating_sub(1)));
        if self.header_only && row >= window.fixed {
            // The header's last row is the rule under it.
            return Place {
                row: window.header.saturating_sub(2),
                column: usize::MAX,
            };
        }

        match window.row_at(row) {
            Some(row) => Place { row, column },
            None if row < window.above => Place { row: 0, column: 0 },
            None => Place {
                row: window.rows.saturating_sub(1),
                column: usize::MAX,
            },
        }
    }

    /// Which way the drag scrolls the mail, with the pointer at `at`, past an
    /// edge the mail goes on behind.
    pub fn overrun(&self, shown: &Shown<'_>, at: Position) -> Option<Direction> {
        if self.header_only {
            return None;
        }

        let (text, window) = (shown.text, &shown.window);
        let top = usize::from(text.y) + self.first(shown);
        let bottom = window.scrolled + usize::from(text.height);
        if usize::from(at.y) < top && window.scrolled > 0 {
            Some(Direction::Up)
        } else if at.y >= text.bottom() && bottom < window.above + window.rows {
            Some(Direction::Down)
        } else {
            None
        }
    }

    /// The window's first row for the drag: one from the body does not reach
    /// the header over it before the body's top shows.
    const fn first(&self, shown: &Shown<'_>) -> usize {
        let window = &shown.window;
        if window.scrolled > 0 && self.place.row >= window.header {
            window.fixed
        } else {
            0
        }
    }
}
