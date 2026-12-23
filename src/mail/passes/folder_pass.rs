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
pub const FIRST_PAGE: ResyncMode = ResyncMode {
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
    resting_until: Option<Instant>,
}

impl FolderPass {
    pub const fn new() -> Self {
        Self {
            walked: Vec::new(),
            left: None,
            unopened: VecDeque::new(),
            resting_until: None,
        }
    }

    pub fn walked(&self) -> &[FolderName] {
        &self.walked
    }

    /// `folder` is cached anew by its newest page: it is walked again.
    pub fn refetched(&mut self, folder: &FolderName) {
        if let Some(left) = &mut self.left
            && self.walked.contains(folder)
            && !left.contains(folder)
        {
            left.push_front(folder.clone());
        }
    }

    /// Whether a Folder's newest page is still to come, which goes before
    /// the other passes' turns.
    pub fn opening(&self) -> bool {
        !self.unopened.is_empty() && self.due()
    }

    pub fn due(&self) -> bool {
        let resting = self
            .resting_until
            .is_some_and(|until| Instant::now() < until);
        let walking = self.left.as_ref().is_none_or(|left| !left.is_empty());
        !resting && (walking || !self.unopened.is_empty())
    }

    /// Lists the Folders on the first step, then fetches the newest page of
    /// each, then one page of the first not yet whole; none the sync
    /// connection's first fetch is on, or will be: a Preview would wait.
    pub async fn step(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<(), Error> {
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

            return Ok(());
        }

        let Some(left) = &mut self.left else {
            return Ok(());
        };

        let inbox_synced = cache.state(FolderName::inbox())?.is_some();
        let next = left.iter().position(|folder| {
            (inbox_synced || folder != FolderName::inbox()) && edge_pager::may_page(cache, folder)
        });
        let Some(at) = next else {
            self.resting_until = Some(Instant::now() + FIRST_FETCH_WAIT);
            return Ok(());
        };

        if !page(server, cache, &left[at], send).await? {
            left.remove(at);
        }

        Ok(())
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
