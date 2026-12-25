use crate::domain::folder_name::FolderName;
use crate::domain::uid::Uid;
use crate::mail::imap::Opening;

/// The ordered UID list: which Message a sequence number from the IDLE
/// connection names. The UIDs are the server's: the Cache may lack one, and
/// each number past it would name the wrong Message (ADR 0046).
pub struct SequenceNumbers {
    /// The `SELECT` that numbered them.
    opening: Opening,
    uid_validity: u32,
    first: Uid,
    /// Messages on the server below `first`.
    older: u32,
    /// The server's UIDs from `first` on, ascending.
    uids: Vec<Uid>,
}

impl SequenceNumbers {
    /// `uids` are every one the server has from `first` on, ascending.
    pub const fn new(
        opening: Opening,
        uid_validity: u32,
        first: Uid,
        older: u32,
        uids: Vec<Uid>,
    ) -> Self {
        Self {
            opening,
            uid_validity,
            first,
            older,
            uids,
        }
    }

    pub const fn folder(&self) -> &FolderName {
        self.opening.folder()
    }

    pub const fn opening(&self) -> &Opening {
        &self.opening
    }

    pub const fn uid_validity(&self) -> u32 {
        self.uid_validity
    }

    pub fn uid(&self, sequence: u32) -> Option<Uid> {
        let index = sequence.checked_sub(self.older + 1)?;
        self.uids.get(usize::try_from(index).ok()?).copied()
    }

    /// Whether `EXISTS` counts Messages not numbered yet.
    pub fn grew(&self, exists: u32) -> bool {
        usize::try_from(exists.saturating_sub(self.older)).is_ok_and(|n| n > self.uids.len())
    }

    /// Takes the expunged Message out, renumbering the ones after it;
    /// returns its UID, or `None` when it is below `first`.
    pub fn expunge(&mut self, sequence: u32) -> Option<Uid> {
        if sequence <= self.older {
            self.older = self.older.saturating_sub(1);
            return None;
        }

        let index = usize::try_from(sequence - self.older - 1).ok()?;
        (index < self.uids.len()).then(|| self.uids.remove(index))
    }

    /// The server's Message count as announced so far.
    pub fn exists(&self) -> u32 {
        self.older + u32::try_from(self.uids.len()).unwrap_or(u32::MAX)
    }

    pub const fn first(&self) -> Uid {
        self.first
    }

    /// The lowest UID a new Message can have.
    pub fn next_uid(&self) -> Uid {
        self.uids.last().map_or(self.first, |last| last.next())
    }

    /// Appends new Messages' UIDs, each above every one numbered.
    pub fn extend(&mut self, uids: impl IntoIterator<Item = Uid>) {
        self.uids.extend(uids);
    }
}
