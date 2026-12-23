use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use crate::{
    cache::Cache,
    domain::folder::{Folder, Role},
    domain::folder_name::FolderName,
    mail::edge_pager,
    mail::imap::{ImapSession, Mode},
    mail::sync::{self, Error, ResyncMode},
    mail::update::Update,
};

/// Messages per page: a Preview asked for meanwhile waits on one page.
const PAGE: u32 = 100;

/// A Folder never synced comes a page at a time from its first fetch on.
const FIRST_PAGE: ResyncMode = ResyncMode {
    open: Mode::Examine,
    window: PAGE,
    page: PAGE,
};

/// How long the pass rests when every Folder left waits on the sync
/// connection's first fetch of it.
const FIRST_FETCH_WAIT: Duration = Duration::from_secs(5);

/// Fetches the newest page of every Folder, so a first open shows at once,
/// then brings every Folder whole into the Cache, a page a step, so the
/// body pass reaches every Message: ADR 0032.
pub struct FolderPass {
    /// Every Folder the pass walks, empty until listed.
    walked: Vec<FolderName>,
    /// Those not yet whole; `None` until listed.
    left: Option<VecDeque<FolderName>>,
    /// Every listed Folder but the Inbox whose newest page is still to come.
    unopened: VecDeque<FolderName>,
    /// Folders found under a UIDVALIDITY the Cache does not have.
    renumbered: Vec<FolderName>,
    resting_until: Option<Instant>,
}

impl FolderPass {
    pub const fn new() -> Self {
        Self {
            walked: Vec::new(),
            left: None,
            unopened: VecDeque::new(),
            renumbered: Vec::new(),
            resting_until: None,
        }
    }

    pub fn walked(&self) -> &[FolderName] {
        &self.walked
    }

    pub const fn renumbered(&mut self) -> &mut Vec<FolderName> {
        &mut self.renumbered
    }

    /// Whether a Folder's newest page is still to come, which goes before
    /// the other passes' turns.
    pub fn opening(&self) -> bool {
        !(self.unopened.is_empty() && self.renumbered.is_empty()) && self.due()
    }

    pub fn due(&self) -> bool {
        let resting = self
            .resting_until
            .is_some_and(|until| Instant::now() < until);
        let walking = self.left.as_ref().is_none_or(|left| !left.is_empty());
        !resting && (walking || !self.unopened.is_empty() || !self.renumbered.is_empty())
    }

    /// Refetches a renumbered Folder, which it returns, else lists the Folders
    /// once, then fetches the newest page of each, then one page of the first
    /// not whole; none the sync connection's first fetch is on, or will be.
    pub async fn step(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<Option<FolderName>, Error> {
        let renumbered = self
            .renumbered
            .iter()
            .position(|f| edge_pager::may_page(cache, f));
        if let Some(at) = renumbered {
            // Kept until done: a dropped connection leaves it to the next.
            let refetched = refetch(server, cache, &self.renumbered[at], send).await?;
            let folder = self.renumbered.remove(at);
            if refetched
                && let Some(left) = &mut self.left
                && self.walked.contains(&folder)
                && !left.contains(&folder)
            {
                left.push_front(folder.clone());
            }

            return Ok(refetched.then_some(folder));
        }

        if self.left.is_none() {
            cache.list_folders(&server.folders().await?)?;
            send(Update::Folders);
            let folders = cache.folders()?;
            let names = folders.iter().map(|folder| folder.name.clone());
            self.unopened = names.filter(|name| name != FolderName::inbox()).collect();
            self.walked = walked(folders);
            self.left = Some(self.walked.iter().cloned().collect());
        }

        let first = self
            .unopened
            .iter()
            .position(|f| edge_pager::may_page(cache, f));
        if let Some(folder) = first.and_then(|at| self.unopened.remove(at)) {
            if cache.state(&folder)?.is_none() {
                page(server, cache, &folder, send).await?;
            }

            return Ok(None);
        }

        let Some(left) = &mut self.left else {
            return Ok(None);
        };

        let inbox_synced = cache.state(FolderName::inbox())?.is_some();
        let next = left.iter().position(|folder| {
            (inbox_synced || folder != FolderName::inbox()) && edge_pager::may_page(cache, folder)
        });
        let Some(at) = next else {
            self.resting_until = Some(Instant::now() + FIRST_FETCH_WAIT);
            return Ok(None);
        };

        let more = page(server, cache, &left[at], send).await?;
        // The page opened it, so it tells whether that is why none came.
        if !more
            && let Some(folder) = left.remove(at)
            && moved(server, cache, &folder)?
        {
            self.renumbered.push(folder);
        }

        Ok(None)
    }
}

/// On Gmail All Mail, which holds every label's Messages once; else every
/// Folder. Trash and Spam come last either way: a Search only counts them.
fn walked(folders: Vec<Folder>) -> Vec<FolderName> {
    let counted = |f: &Folder| matches!(f.role, Some(Role::Trash | Role::Spam));
    let all = folders.iter().any(|f| f.role == Some(Role::All));
    let (last, rest): (Vec<_>, Vec<_>) = folders.into_iter().partition(counted);
    let first = rest
        .into_iter()
        .filter(|f| !all || f.role == Some(Role::All));
    first.chain(last).map(|f| f.name).collect()
}

/// Whether the open `folder` has another UIDVALIDITY than the Cache's.
fn moved(server: &ImapSession, cache: &Cache, folder: &FolderName) -> Result<bool, Error> {
    let opened = server.opened(folder, Mode::Examine);
    let known = cache.state(folder)?;
    Ok(opened
        .zip(known)
        .is_some_and(|(opened, known)| opened.uid_validity != known.uid_validity))
}

/// Puts the newest page of `folder` in place of the rows cached under its
/// old UIDVALIDITY, unless the sync connection did first. False when the
/// server refused it.
async fn refetch(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    send: &impl Fn(Update),
) -> Result<bool, Error> {
    if moved(server, cache, folder)? || server.opened(folder, Mode::Examine).is_none() {
        let resynced = sync::resync(server, cache, folder, FIRST_PAGE, sync::Progress::SILENT);
        match resynced.await {
            Ok(Some(_)) => {}
            Ok(None) => return Ok(false),
            Err(Error::Imap(error)) if error.refusal().is_some() => {
                tracing::warn!("refetching {folder} was refused: {error}");
                return Ok(false);
            }
            Err(error) => return Err(error),
        }
    }

    // The rows first: the bodies asked for next are theirs.
    send(Update::Inbox);
    send(Update::Refetched(folder.clone()));
    Ok(true)
}

/// The newest page of `folder` when it was never synced, else the page
/// older than every cached one. Returns whether more is left of it.
async fn page(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    send: &impl Fn(Update),
) -> Result<bool, Error> {
    let fetched = if cache.state(folder)?.is_none() {
        // Examined: the sync connection's Mark Read never comes this way.
        let resynced = sync::resync(server, cache, folder, FIRST_PAGE, sync::Progress::SILENT);
        resynced.await.map(|resynced| resynced.is_some())
    } else if cache.oldest_uid(folder)?.is_none() {
        return Ok(false);
    } else {
        older(server, cache, folder).await
    };

    match fetched {
        Ok(more) => {
            send(Update::Inbox);
            Ok(more && cache.oldest_uid(folder)?.is_some())
        }
        Err(Error::Imap(error)) if error.refusal().is_some() => {
            tracing::warn!("fetching {folder} whole was refused: {error}");
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

/// The page older than every cached one; whether more is left. Nothing
/// below means the server has nothing older, or the Folder is gone or
/// renumbered.
async fn older(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
) -> Result<bool, Error> {
    let page = edge_pager::page(server, cache, folder, PAGE, |_, _| {}).await?;
    Ok(page.nothing_below.is_none())
}
