//! What one connection was told of the Folder it opened.

use std::{collections::HashMap, num::NonZeroU32};

use imap_next::{
    imap_types::{core::Vec1, fetch::MessageDataItem, response::Data},
    server::Server,
};

use super::{Folder, flags};

/// A Message's `\Seen` and `\Flagged`.
type Told = (bool, bool);

/// Each Message's UID and flags as the connection knows them, in sequence
/// order.
#[derive(Default)]
pub(super) struct View(Vec<(u32, Told)>);

impl View {
    /// As an `EXAMINE` or a `SELECT` of `folder` leaves it.
    pub(super) fn of(folder: &Folder) -> Self {
        Self(told(folder))
    }

    pub(super) fn told(&self, uid: u32) -> bool {
        self.0.iter().any(|&(told, _)| told == uid)
    }

    pub(super) fn len(&self) -> u32 {
        u32::try_from(self.0.len()).unwrap()
    }

    /// Tells the client what changed in `folder` since, as Gmail does:
    /// expunges lowest first, each renumbering the rest, flags without the
    /// UID, then the count, after an expunge too. Only a change of `Told` is.
    pub(super) fn announce(&mut self, server: &mut Server, folder: &Folder) {
        let view = &mut self.0;
        let now = told(folder);
        let current: HashMap<_, _> = now.iter().copied().collect();
        let held = view.len();
        let mut index = 0;
        while index < view.len() {
            if current.contains_key(&view[index].0) {
                index += 1;
                continue;
            }

            view.remove(index);
            let number = NonZeroU32::new(u32::try_from(index + 1).unwrap()).unwrap();
            server.enqueue_data(Data::Expunge(number));
        }

        for (number, (uid, known)) in (1..).zip(view.iter_mut()) {
            let current = current[uid];
            if current != *known {
                *known = current;
                let stored = folder.messages.iter().find(|m| m.uid == *uid).unwrap();
                server.enqueue_data(Data::Fetch {
                    seq: NonZeroU32::new(number).unwrap(),
                    items: Vec1::from(MessageDataItem::Flags(flags(&stored.message))),
                });
            }
        }

        let last = view.last().map_or(0, |&(uid, _)| uid);
        let before = view.len();
        view.extend(now.into_iter().filter(|&(uid, _)| uid > last));
        if view.len() > before || before < held {
            server.enqueue_data(Data::Exists(u32::try_from(view.len()).unwrap()));
        }
    }
}

/// Each Message's UID and flags, in sequence order.
fn told(folder: &Folder) -> Vec<(u32, Told)> {
    folder
        .messages
        .iter()
        .map(|m| (m.uid, (m.message.seen, m.message.starred)))
        .collect()
}
