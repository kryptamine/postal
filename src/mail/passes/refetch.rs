use crate::{
    cache::Cache,
    domain::folder_name::FolderName,
    mail::edge_pager,
    mail::imap::{ImapSession, Mode},
    mail::passes::folder_pass::FIRST_PAGE,
    mail::sync::{self, Error},
    mail::update::Update,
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

    /// Refetches the first Folder due, and returns it once its UIDs reach
    /// its Messages.
    pub async fn step(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<Option<FolderName>, Error> {
        let Some(at) = self.next(cache) else {
            return Ok(None);
        };

        // Kept until done: a dropped connection leaves it to the next.
        let fetched = newest(server, cache, &self.renumbered[at]).await;
        let refusal = match &fetched {
            Err(Error::Imap(error)) if error.refusal().is_some() => Some(error.to_string()),
            _ => None,
        };
        if let Some(error) = refusal {
            let folder = self.renumbered.remove(at);
            tracing::warn!("refetching {folder} was refused: {error}");
            self.refused.push(folder);
            return Ok(None);
        }

        let fetched = fetched?;
        let folder = self.renumbered.remove(at);
        if !fetched {
            return Ok(None);
        }

        // The rows first: the bodies asked for next are theirs.
        send(Update::Inbox);
        send(Update::Refetched(folder.clone()));
        Ok(Some(folder))
    }
}

/// Puts the newest page of `folder` in place of the rows cached under its
/// old UIDVALIDITY, unless the sync connection did first. False when the
/// server no longer has it.
async fn newest(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
) -> Result<bool, Error> {
    if let Some(open) = server.opened(folder, Mode::Examine)
        && !cache.renumbered(folder, open.uid_validity)?
    {
        return Ok(true);
    }

    let resynced = sync::resync(server, cache, folder, FIRST_PAGE, sync::Progress::SILENT);
    Ok(resynced.await?.is_some())
}
