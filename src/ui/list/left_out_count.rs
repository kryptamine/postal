use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
};

use crate::{cache::Reader, domain::left_out::LeftOut, ui::list::left_out_tally::count};

/// Counts the Threads a Query matches in Trash and Spam on a thread of its
/// own: every match of the Query is read for it, 220 ms at 500,000
/// Messages. See docs/adr/0044-a-search-counts-what-trash-and-spam-hold.md.
pub struct LeftOutCount {
    asks: Sender<(u64, String)>,
    counts: Receiver<(u64, LeftOut)>,
    /// The last Query asked, by which its count is told from an earlier one's.
    asked: u64,
    waiting: bool,
}

impl LeftOutCount {
    /// Counts on `reader` until dropped.
    pub fn start(reader: Reader) -> Self {
        let (asks, asked) = mpsc::channel::<(u64, String)>();
        let (counted, counts) = mpsc::channel();
        thread::spawn(move || {
            while let Ok(mut ask) = asked.recv() {
                // Only the last Query typed is worth a count.
                while let Ok(later) = asked.try_recv() {
                    ask = later;
                }

                let (id, query) = ask;
                if counted.send((id, count(&reader, &query))).is_err() {
                    break;
                }
            }
        });

        Self {
            asks,
            counts,
            asked: 0,
            waiting: false,
        }
    }

    pub fn ask(&mut self, query: &str) {
        self.asked += 1;
        self.waiting = self.asks.send((self.asked, query.to_owned())).is_ok();
    }

    /// Drops the count under way: its Query is no longer the one shown.
    pub const fn forget(&mut self) {
        self.asked += 1;
        self.waiting = false;
    }

    pub const fn waiting(&self) -> bool {
        self.waiting
    }

    /// The count of the last Query asked, once: of no Threads when Trash
    /// and Spam hold no match, or when the thread is gone.
    pub fn take(&mut self) -> Option<LeftOut> {
        loop {
            match self.counts.try_recv() {
                Ok((id, counted)) if id == self.asked => {
                    self.waiting = false;
                    return Some(counted);
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    return std::mem::take(&mut self.waiting).then_some(LeftOut::NONE);
                }
            }
        }
    }
}
