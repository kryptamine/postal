use std::path::PathBuf;

use crate::{
    compose::draft_notes::DraftNotes, domain::label_change::LabelChange,
    domain::per_account::AccountId, domain::thread::Key,
};

/// What an Undo takes back.
pub enum Undo {
    /// A Delete, an Archive or a Move: each Account's batch in the Cache,
    /// and the Thread selected when it was made.
    Move(Vec<(AccountId, i64)>, Option<Key>),
    /// Labels changed on Messages of this Account, and the Thread selected.
    Labels(AccountId, Vec<LabelChange>, Option<Key>),
    /// A discarded Draft: its file, what the file held, the address it goes
    /// out from and what it answers.
    Discard(PathBuf, String, DraftNotes),
    /// A Send held in the Outbox: alive while its `.eml` is at this path,
    /// which SMTP's claim or an answer takes away.
    Send(PathBuf),
}
