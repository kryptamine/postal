//! Where the fake stops answering until a test releases it.

use std::{sync::Mutex, time::Duration};

use imap_next::imap_types::{
    command::CommandBody,
    fetch::MacroOrMessageDataItemNames,
    search::SearchKey,
    sequence::{SeqOrUid, Sequence, SequenceSet},
};

use super::{
    Inbox,
    fetch::{Asking, PartAsked, body_parts, whole_body},
};

/// Where the server stops answering until `FakeImap::release`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stall {
    /// Before the greeting: the client sees no byte at all.
    Greeting,
    /// After a `FETCH` or `UID FETCH` is recorded, before its answer.
    Fetch,
    /// As `Fetch`, but only for a fetch of body parts alone, as a Snippet's.
    Part,
    /// As `Part`, but only for a fetch of more than a Snippet's octets, as
    /// the body index's.
    Index,
    /// As `Fetch`, but only for a fetch of a Message's body: `BODY[]`, or
    /// the header asked with its text parts.
    Body,
    /// As `Fetch`, but only for a `FETCH` by sequence number, as the first
    /// fetch and a page of older Messages send.
    Sequence,
    /// As `Sequence`, but only for a range that stops short of `*`: every
    /// page of the first fetch past its first, and a page of older Messages.
    Older,
    /// As `Older`, but only for a range from the first Message: the oldest
    /// page of a first fetch, or of older Messages.
    Oldest,
    /// As `Sequence`, but only on a connection whose Folder was `EXAMINE`d,
    /// as the fetch connection opens one.
    Examined,
    /// As `Fetch`, but only for a `UID FETCH` up to `*`, as new mail is asked
    /// for.
    Since,
    /// As `Fetch`, but only for a `UID FETCH` of a list of UIDs with this one
    /// in it.
    Listing(u32),
    /// After a `UID SEARCH UID` is recorded, before its answer.
    Search,
    /// After a `UID SEARCH UNSEEN` is recorded, before its answer: a resync
    /// has opened its Folder and written nothing yet.
    Unseen,
    /// After a `UID MOVE` is recorded, before it is made.
    Move,
    /// After a `UID STORE` is recorded, before it is made.
    Store,
}

pub(super) async fn wait_unless_stalled(inbox: &Mutex<Inbox>, stall: Stall, cut: Option<u64>) {
    while {
        let inbox = inbox.lock().unwrap();
        inbox.stalls.contains(&stall) && cut.is_none_or(|c| inbox.cut == c)
    } {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Holds a `FETCH`, a `UID SEARCH`, a `UID MOVE` or a `UID STORE` while a stall covers it;
/// `writable` when the connection's Folder was `SELECT`ed. Returns false
/// when `fail` cut the connection while it waited.
pub(super) async fn wait_unless_command_stalled(
    inbox: &Mutex<Inbox>,
    body: &CommandBody<'static>,
    writable: bool,
    cut: u64,
) -> bool {
    match body {
        CommandBody::Fetch {
            sequence_set,
            macro_or_item_names,
            uid,
            ..
        } => {
            if !uid && !open_ended(sequence_set) {
                wait_unless_stalled(inbox, Stall::Older, Some(cut)).await;
                if from_first(sequence_set) {
                    wait_unless_stalled(inbox, Stall::Oldest, Some(cut)).await;
                }
            }

            if *uid && open_ended(sequence_set) {
                wait_unless_stalled(inbox, Stall::Since, Some(cut)).await;
            }

            if let Some(named) =
                listing_stall(inbox).filter(|&named| *uid && names(sequence_set, named))
            {
                wait_unless_stalled(inbox, Stall::Listing(named), Some(cut)).await;
            }

            if !uid && !writable {
                wait_unless_stalled(inbox, Stall::Examined, Some(cut)).await;
            }

            wait_unless_fetch_stalled(inbox, macro_or_item_names, *uid, cut).await;
        }
        CommandBody::Search { criteria, .. }
            if matches!(criteria.as_ref(), [SearchKey::Uid(_)]) =>
        {
            wait_unless_stalled(inbox, Stall::Search, Some(cut)).await;
        }
        CommandBody::Search { criteria, .. }
            if matches!(criteria.as_ref(), [SearchKey::Unseen]) =>
        {
            wait_unless_stalled(inbox, Stall::Unseen, Some(cut)).await;
        }
        CommandBody::Move { .. } => wait_unless_stalled(inbox, Stall::Move, Some(cut)).await,
        CommandBody::Store { .. } => wait_unless_stalled(inbox, Stall::Store, Some(cut)).await,
        _ => {}
    }

    inbox.lock().unwrap().cut == cut
}

pub(super) async fn wait_unless_fetch_stalled(
    inbox: &Mutex<Inbox>,
    items: &MacroOrMessageDataItemNames<'static>,
    uid: bool,
    cut: u64,
) {
    wait_unless_stalled(inbox, Stall::Fetch, Some(cut)).await;
    if !uid {
        wait_unless_stalled(inbox, Stall::Sequence, Some(cut)).await;
    }

    // A body fetch asks for parts too, along with the header.
    let parts = body_parts(items);
    let header = parts.iter().any(|p| p.section == Asking::Header);
    if !parts.is_empty() && !header {
        wait_unless_stalled(inbox, Stall::Part, Some(cut)).await;
        let past_a_snippet = |p: &PartAsked| p.partial.is_some_and(|(_, len)| len.get() > 2048);
        if parts.iter().any(past_a_snippet) {
            wait_unless_stalled(inbox, Stall::Index, Some(cut)).await;
        }
    }

    if whole_body(items) || header {
        wait_unless_stalled(inbox, Stall::Body, Some(cut)).await;
    }
}

fn listing_stall(inbox: &Mutex<Inbox>) -> Option<u32> {
    let inbox = inbox.lock().unwrap();
    inbox.stalls.iter().find_map(|stall| match stall {
        Stall::Listing(uid) => Some(*uid),
        _ => None,
    })
}

fn names(set: &SequenceSet, uid: u32) -> bool {
    let named = Sequence::Single(SeqOrUid::Value(uid.try_into().unwrap()));
    let listed = set.0.as_ref();
    listed.len() > 1 && listed.contains(&named)
}

fn open_ended(set: &SequenceSet) -> bool {
    set.0.as_ref().iter().any(|sequence| match sequence {
        Sequence::Single(single) => *single == SeqOrUid::Asterisk,
        Sequence::Range(from, to) => *from == SeqOrUid::Asterisk || *to == SeqOrUid::Asterisk,
    })
}

fn from_first(set: &SequenceSet) -> bool {
    let first = SeqOrUid::Value(1.try_into().unwrap());
    set.0.as_ref().iter().any(|sequence| match sequence {
        Sequence::Single(single) => *single == first,
        Sequence::Range(from, to) => *from == first || *to == first,
    })
}
