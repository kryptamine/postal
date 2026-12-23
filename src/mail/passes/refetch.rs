use crate::{
    cache::Cache,
    domain::folder_name::FolderName,
    mail::edge_pager,
    mail::imap::ImapSession,
    mail::passes::folder_pass::FIRST_PAGE,
    mail::sync::{self, Error},
};

/// Caches anew each Folder the server renumbered: ADR 0032.
pub struct Refetch {
    renumbered: Vec<FolderName>,
    /// Asked for again on the next connection: still open under its new
    /// UIDVALIDITY, each would be found renumbered at once.
    refused: Vec<FolderName>,
}

impl Refetch {
    pub const fn new() -> Self {
        Self {
            renumbered: Vec::new(),
            refused: Vec::new(),
        }
    }

    pub fn reconnected(&mut self) {
        self.renumbered.append(&mut self.refused);
    }

    /// Queues the open Folder when it has another UIDVALIDITY than the
    /// Cache's, whichever work opened it.
    pub fn look(&mut self, server: &ImapSession, cache: &Cache) -> Result<(), Error> {
        let Some((folder, uid_validity)) = server.current() else {
            return Ok(());
        };

        let known = self.renumbered.contains(folder) || self.refused.contains(folder);
        if !known && cache.renumbered(folder, uid_validity)? {
            tracing::warn!("{folder} has a new UIDVALIDITY");
            self.renumbered.push(folder.clone());
        }

        Ok(())
    }

    /// Whether a Folder waits that no first fetch is writing.
    pub fn due(&self, cache: &Cache) -> bool {
        self.next(cache).is_some()
    }

    fn next(&self, cache: &Cache) -> Option<usize> {
        self.renumbered
            .iter()
            .position(|folder| edge_pager::may_page(cache, folder))
    }

    /// Another connection cached `folder` anew first.
    pub fn refetched(&mut self, folder: &FolderName) {
        self.renumbered.retain(|renumbered| renumbered != folder);
        self.refused.retain(|refused| refused != folder);
    }

    /// Puts the newest page of the first Folder due in place of its rows.
    pub async fn step(&mut self, server: &mut ImapSession, cache: &Cache) -> Result<(), Error> {
        let Some(at) = self.next(cache) else {
            return Ok(());
        };

        // Kept until done: a dropped connection leaves it to the next.
        let folder = &self.renumbered[at];
        let resynced = sync::resync(server, cache, folder, FIRST_PAGE, sync::Progress::SILENT);
        match resynced.await {
            Ok(_) => {
                self.renumbered.remove(at);
            }
            Err(Error::Imap(error)) if error.refusal().is_some() => {
                tracing::warn!("refetching {folder} was refused: {error}");
                self.refused.push(self.renumbered.remove(at));
            }
            Err(error) => return Err(error),
        }

        Ok(())
    }
}
