use crate::domain::folder_name::FolderName;
use crate::domain::uid::Uid;
use crate::mail::imap::Opening;

/// The ordered UID list: which cached Message a sequence number from the
/// IDLE connection names. The Cache holds the newest Messages without gaps,
/// so a sequence number past the older ones indexes straight into it.
pub struct SequenceNumbers {
    /// The `SELECT` that numbered them.
    opening: Opening,
    /// What the `uids` hold under.
    uid_validity: u32,
    /// Messages on the server older than every cached one.
    older: u32,
    /// The cached UIDs, ascending.
    uids: Vec<Uid>,
}

impl SequenceNumbers {
    /// Numbers the ascending `uids` from `oldest`, a UID and the sequence
    /// number the open gave it; a row cached below it since is left out.
    pub fn new(
        opening: Opening,
        uid_validity: u32,
        oldest: Option<(Uid, u32)>,
        mut uids: Vec<Uid>,
    ) -> Self {
        let (oldest, sequence) = oldest.unwrap_or((Uid::new(0), 1));
        uids.retain(|&uid| uid >= oldest);
        Self {
            opening,
            uid_validity,
            older: sequence - 1,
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

    /// Whether `EXISTS` counts Messages the Cache does not hold yet.
    pub fn grew(&self, exists: u32) -> bool {
        usize::try_from(exists.saturating_sub(self.older)).is_ok_and(|n| n > self.uids.len())
    }

    /// Takes the expunged Message out, renumbering the ones after it;
    /// returns its UID, or `None` when it was older than the Cache.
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

    pub fn oldest(&self) -> Option<Uid> {
        self.uids.first().copied()
    }

    /// The lowest UID a new Message can have.
    pub fn next_uid(&self) -> Uid {
        self.uids.last().map_or(Uid::new(1), |last| last.next())
    }

    /// Appends new Messages' UIDs, each above every cached one.
    pub fn extend(&mut self, uids: impl IntoIterator<Item = Uid>) {
        self.uids.extend(uids);
    }
}
