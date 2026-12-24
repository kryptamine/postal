use std::collections::HashSet;

use crate::{
    cache::{self, Arrivals, Cache},
    domain::listing::Listing,
    domain::per_account::PerAccount,
    domain::shown::Shown,
    domain::thread::Key,
    domain::thread_row::ThreadRow,
    ui::list::card_windows::{CardWindows, Found, Near},
};

/// The shown Folder's Message List: every Thread's row, and the cards of
/// those in the windows around the selection and the screen. See
/// docs/adr/0022-the-message-list-holds-thread-keys-and-reads-cards-for-the-window.md.
pub struct FolderList {
    rows: Vec<ThreadRow>,
    /// All Inboxes' edge in seconds: Messages arrived before it stay out
    /// of the cards as of the rows (ADR 0014).
    since: Option<i64>,
    cards: CardWindows,
    /// The keys a window reads, kept for its buffer.
    wanted: HashSet<Key>,
}

impl FolderList {
    pub fn new(rows: Vec<ThreadRow>, since: Option<i64>) -> Self {
        Self {
            rows,
            since,
            cards: CardWindows::default(),
            wanted: HashSet::new(),
        }
    }

    /// Takes the rows the Cache holds now; the next `fill` reads the
    /// cards again into the same buffers.
    pub fn reset(&mut self, rows: Vec<ThreadRow>, since: Option<i64>) {
        self.rows = rows;
        self.since = since;
        self.cards.forget();
    }

    /// Its rows' buffer, emptied, for the Cache to read the rows into anew.
    pub fn take_rows(&mut self) -> Vec<ThreadRow> {
        let mut rows = std::mem::take(&mut self.rows);
        rows.clear();
        rows
    }

    pub const fn rows(&self) -> usize {
        self.rows.len()
    }

    /// Scans the rows: well under a millisecond at 100,000.
    pub fn find(&self, key: Key) -> Option<usize> {
        self.rows.iter().position(|row| row.key == key)
    }

    pub fn key(&self, row: usize) -> Option<Key> {
        self.rows.get(row).map(|row| row.key)
    }

    /// The Thread at `row`, when a window holds it.
    pub fn found(&self, row: usize) -> Option<Found<'_>> {
        self.cards.find(row, self.key(row)?)
    }

    /// Reads the cards `near` needs unless the windows hold them already;
    /// `shown` names each Account's Folder.
    pub fn fill(
        &mut self,
        caches: &PerAccount<Cache>,
        shown: &Shown,
        near: Near,
    ) -> Result<(), cache::Error> {
        let (rows, wanted) = (&self.rows, &mut self.wanted);
        let since = self.since.unwrap_or(i64::MIN);
        self.cards.fill(near, rows.len(), |window, listing| {
            let rows = &rows[window];
            let (Some(newest), Some(oldest)) = (rows.first(), rows.last()) else {
                return Ok(());
            };

            wanted.clear();
            wanted.extend(rows.iter().map(|row| row.key));
            let arrivals = Arrivals {
                within: oldest.newest.0..=newest.newest.0,
                since,
            };

            listing.refill(|here, elsewhere| {
                for (account, cache) in caches.iter() {
                    if let Some(folder) = shown.of(account) {
                        let keep = |key| wanted.contains(&key);
                        cache.window(folder, &arrivals, keep, (&mut *here, &mut *elsewhere))?;
                    }
                }

                Ok(())
            })
        })
    }

    /// The Threads among `keys` its rows hold, read whole whether the
    /// windows hold them or not; `shown` names each Account's Folder.
    pub fn listing_of(
        &self,
        caches: &PerAccount<Cache>,
        shown: &Shown,
        keys: &HashSet<Key>,
    ) -> Result<Listing, cache::Error> {
        let mut newest = self
            .rows
            .iter()
            .filter(|row| keys.contains(&row.key))
            .map(|row| row.newest.0);
        let mut listing = Listing::empty();
        let Some(first) = newest.next() else {
            return Ok(listing);
        };

        let (from, to) = newest.fold((first, first), |(lo, hi), at| (lo.min(at), hi.max(at)));
        let arrivals = Arrivals {
            within: from..=to,
            since: self.since.unwrap_or(i64::MIN),
        };

        let filled: Result<(), cache::Error> = listing.refill(|here, elsewhere| {
            for (account, cache) in caches.iter() {
                if let Some(folder) = shown.of(account) {
                    let keep = |key| keys.contains(&key);
                    cache.window(folder, &arrivals, keep, (&mut *here, &mut *elsewhere))?;
                }
            }

            Ok(())
        });

        filled.map(|()| listing)
    }
}
