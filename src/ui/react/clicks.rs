use std::time::Duration;

use ratatui::layout::Position;
use tokio::time::Instant;

use crate::ui::react::click::Took;

/// The longest from one press of a double click to the next.
const APART: Duration = Duration::from_millis(400);

/// Presses in a row at one place, a column of slip allowed.
#[derive(Default)]
pub struct Clicks {
    last: Option<(Position, Instant, u8)>,
    /// What the first of them did.
    pub took: Option<Took>,
}

impl Clicks {
    /// Which press of a row this one is: 1, 2 or 3, then 1 again.
    pub fn press(&mut self, at: Position, now: Instant) -> u8 {
        let before = self.last.filter(|(was, when, _)| {
            was.y == at.y && was.x.abs_diff(at.x) <= 1 && now < *when + APART
        });
        let count = before.map_or(1, |(.., count)| count % 3 + 1);
        self.last = Some((at, now, count));
        if count == 1 {
            self.took = None;
        }

        count
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
