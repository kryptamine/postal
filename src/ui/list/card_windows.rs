use std::ops::Range;

use crate::{
    cache,
    domain::listing::Listing,
    domain::message::Message,
    domain::thread::{Key, Thread},
};

/// Screens of cards read either side of the one shown, so that scrolling
/// mostly reads no Cache.
const MARGIN: usize = 3;

/// The cards a list holds.
#[derive(Default)]
pub struct CardWindows {
    /// Those around the selection.
    selection: Window,
}

struct Window {
    /// The rows whose Threads `listing` holds.
    rows: Range<usize>,
    listing: Listing,
}

/// Where a list needs its cards.
#[derive(Clone, Copy)]
pub struct Near {
    pub selected: usize,
    /// How many cards the list shows at most.
    pub screen: usize,
}

/// A Thread with the cards read beside it.
#[derive(Clone, Copy)]
pub struct Found<'a> {
    pub thread: &'a Thread,
    pub listing: &'a Listing,
}

impl<'a> Found<'a> {
    pub fn newest(&self) -> Option<&'a Message> {
        self.listing.newest(self.thread)
    }
}

impl CardWindows {
    /// The next `fill` reads every card anew, into the same buffers.
    pub const fn forget(&mut self) {
        self.selection.rows = 0..0;
    }

    /// The Thread `key` at `row`, when the window holds that row.
    pub fn find(&self, row: usize, key: Key) -> Option<Found<'_>> {
        if !self.selection.rows.contains(&row) {
            return None;
        }

        let listing = &self.selection.listing;
        let thread = listing.threads().get(listing.find(key)?)?;
        Some(Found { thread, listing })
    }

    /// Has `read` fill the window anew when it lacks a row within a screen of
    /// where `near` needs it, of `all` rows.
    pub fn fill(
        &mut self,
        near: Near,
        all: usize,
        mut read: impl FnMut(Range<usize>, &mut Listing) -> Result<(), cache::Error>,
    ) -> Result<(), cache::Error> {
        self.selection
            .fill((near.selected, near.screen), all, &mut read)
    }
}

impl Default for Window {
    fn default() -> Self {
        Self {
            rows: 0..0,
            listing: Listing::empty(),
        }
    }
}

impl Window {
    fn fill(
        &mut self,
        near: (usize, usize),
        all: usize,
        read: &mut impl FnMut(Range<usize>, &mut Listing) -> Result<(), cache::Error>,
    ) -> Result<(), cache::Error> {
        let Some(rows) = self.lacks(near, all) else {
            return Ok(());
        };

        self.rows = rows.clone();
        read(rows, &mut self.listing)
    }

    /// The rows of `all` to read around `row` for a list `screen` cards
    /// tall; `None` while it holds those within a screen of it.
    fn lacks(&self, (row, screen): (usize, usize), all: usize) -> Option<Range<usize>> {
        let near = row.saturating_sub(screen)..(row + screen + 1).min(all);
        let holds = self.rows.start <= near.start && near.end <= self.rows.end;
        if holds && !self.rows.is_empty() || near.is_empty() {
            return None;
        }

        let margin = MARGIN * screen;
        Some(row.saturating_sub(margin)..(row + margin + 1).min(all))
    }
}
