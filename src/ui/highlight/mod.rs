use std::ops::Range;

use crate::ui::scene::{page::Page, place::Place, within::Within};

pub mod paint;
pub mod paragraph;
pub mod passage;
pub mod start;
pub mod word;

/// Text of a mail marked with the mouse, by its place in the mail, so that it
/// scrolls with it.
pub struct Highlight {
    pub on: Within,
    start: Place,
    /// The last glyph is part of it.
    end: Place,
}

impl Highlight {
    /// From one place to the other, whichever comes first.
    pub fn between(on: Within, (from, to): (Place, Place)) -> Self {
        Self {
            on,
            start: from.min(to),
            end: from.max(to),
        }
    }

    pub const fn ends(&self) -> (Place, Place) {
        (self.start, self.end)
    }
}

/// The columns of row `row` from `start` to `end`, which is one of them, past
/// the last one of the row too. A row that goes on from one of them starts
/// after its indent.
fn columns(page: &Page<'_>, (start, end): (Place, Place), row: usize) -> Range<usize> {
    if !(start.row..=end.row).contains(&row) {
        return 0..0;
    }

    let from = if row == start.row {
        start.column
    } else {
        page.goes_on(row).map_or(0, |on| on.indent)
    };

    let to = if row == end.row {
        end.column.saturating_add(1)
    } else {
        usize::MAX
    };

    from..to
}
