use crate::{
    cache::{self, Cache, Changes, Reported},
    domain::folder_name::FolderName,
    domain::sync_state::SyncState,
    domain::uid::Uid,
    mail::connection::outage::Outage,
    mail::imap::{self, Examined, ImapSession, Mode},
    mail::status::Status,
};

/// The first run, and a run after a UIDVALIDITY change, fetches this many of
/// the newest Messages.
const WINDOW: u32 = 500;

/// Messages per page of that first fetch: the Message List shows the first
/// page while the rest comes, and a dropped connection keeps those written.
const PAGE: u32 = 50;

/// How a resync opens its Folder, and how many of the newest Messages its
/// first fetch takes, `page` at a time.
#[derive(Clone, Copy)]
pub struct ResyncMode {
    pub open: Mode,
    pub window: u32,
    pub page: u32,
}

/// The shown Folder's: a Mark Read can be stored on it (ADR 0011).
pub const SELECTED: ResyncMode = ResyncMode {
    open: Mode::Select,
    window: WINDOW,
    page: PAGE,
};

pub const EXAMINED: ResyncMode = ResyncMode {
    open: Mode::Examine,
    window: WINDOW,
    page: PAGE,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Imap(#[from] imap::Error),
    #[error(transparent)]
    Cache(#[from] cache::Error),
    /// `EXAMINE` or `SELECT` was refused: the server no longer has the Folder.
    #[error(transparent)]
    Gone(imap::Error),
}

impl Error {
    /// Why the connection's work stopped; a fresh connection starts it over.
    pub fn outage(&self) -> Outage {
        match self {
            Self::Imap(source) => source.outage().unwrap_or(Outage::Failed),
            Self::Cache(_) | Self::Gone(_) => Outage::Failed,
        }
    }

    pub fn signed_out(&self) -> bool {
        matches!(self, Self::Imap(source) if source.signed_out())
    }

    /// The server took the sign-in but keeps the mailbox closed.
    pub fn closed(&self) -> bool {
        matches!(self, Self::Imap(source) if source.unconnected())
    }
}

/// Opens `folder` as `mode` unless the open Folder covers it; `Gone` when refused.
pub async fn open(server: &mut ImapSession, folder: &FolderName, mode: Mode) -> Result<(), Error> {
    server.open(folder, mode).await.map_err(gone)
}

/// Opens `folder` as `mode` for UIDs the Cache queued; false once the server
/// no longer has it, or its UIDVALIDITY is no longer the Cache's, as the
/// UIDs name other Messages then.
pub async fn open_queued(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    mode: Mode,
) -> Result<bool, Error> {
    match open(server, folder, mode).await {
        Err(Error::Gone(error)) => {
            tracing::warn!("{folder} is gone: {error}");
            return Ok(false);
        }
        result => result?,
    }

    let known = cache.state(folder)?;
    let held = known.is_none_or(|known| known.uid_validity == server.uid_validity());
    if !held {
        tracing::warn!("{folder} has a new UIDVALIDITY");
    }

    Ok(held)
}

/// Opens `folder` as `mode` and returns what it saw; `Gone` when refused.
pub async fn reopen(
    server: &mut ImapSession,
    folder: &FolderName,
    mode: Mode,
) -> Result<Examined, Error> {
    server.reopen(folder, mode).await.map_err(gone)
}

/// A refusal to open a Folder means the server no longer has it.
fn gone(error: imap::Error) -> Error {
    if error.refusal().is_some() {
        Error::Gone(error)
    } else {
        Error::Imap(error)
    }
}

/// What a resync tells as it goes: `report` follows a first fetch, then
/// says `Live`; `written` follows each page that fetch writes.
#[derive(Clone, Copy)]
pub struct Progress<'a> {
    pub report: &'a dyn Fn(Status),
    pub written: &'a dyn Fn(),
}

impl Progress<'_> {
    /// For a resync no screen watches.
    pub const SILENT: Progress<'static> = Progress {
        report: &|_| {},
        written: &|| {},
    };
}

/// Brings the Cache up to the server's `folder`; returns what its open saw
/// and what it wrote. A first fetch writes a page at a time (ADR 0040), any
/// other resync in one transaction.
pub async fn resync(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    mode: ResyncMode,
    progress: Progress<'_>,
) -> Result<(Examined, Changes), Error> {
    let examined = reopen(server, folder, mode.open).await?;
    let unread = server.unread_count().await?;
    let reported = Reported::new(examined.state, examined.exists, unread);
    let known = cache.state(folder)?;
    let cached = cache.uids(folder)?;
    let changes = match known {
        Some(known) if known.uid_validity == examined.state.uid_validity && !cached.is_empty() => {
            let changes = update(server, &examined, known, &cached, reported).await?;
            cache.apply(folder, &changes)?;
            changes
        }
        _ => {
            if let Some(known) = known
                && known.uid_validity != examined.state.uid_validity
            {
                tracing::info!(
                    "UIDVALIDITY of {folder} changed from {} to {}: refetching it",
                    known.uid_validity,
                    examined.state.uid_validity
                );
            }

            let first = First {
                folder,
                mode,
                progress,
            };
            first.fetch(server, cache, reported).await?
        }
    };

    (progress.report)(Status::Live);
    Ok((examined, changes))
}

/// A first fetch of the open `folder`: the newest `mode.window` Messages,
/// `mode.page` at a time.
struct First<'a> {
    folder: &'a FolderName,
    mode: ResyncMode,
    progress: Progress<'a>,
}

impl First<'_> {
    /// Writes the newest page in place of every cached row, with the state
    /// the open saw, then each older page below it.
    async fn fetch(
        self,
        server: &mut ImapSession,
        cache: &Cache,
        reported: Reported,
    ) -> Result<Changes, Error> {
        let Self {
            folder,
            mode,
            progress,
        } = self;
        let _fetching = cache.first_fetch(folder);
        let exists = reported.exists;
        let total = exists.min(mode.window);
        let syncing = |done| (progress.report)(Status::Syncing { done, total });
        let mut done = total.min(mode.page);
        let newest = if exists == 0 {
            tracing::info!("{folder} is empty");
            Vec::new()
        } else {
            syncing(0);
            server.newest(exists, done, syncing).await?
        };

        let mut changes = Changes::replacing(reported, newest);
        cache.apply(folder, &changes)?;
        (progress.written)();
        let Some(mut oldest) = changes.new.iter().map(|new| new.row.uid).min() else {
            return Ok(changes);
        };

        // Plain `FETCH`es alone between the pages, so no `EXPUNGE` renumbers them.
        let mut before = exists + 1 - done;
        while done < total {
            // The other connection's first fetch replaced the rows: a page
            // below them would leave a gap, which IDLE's numbering forbids.
            if cache.oldest_uid(folder)? != Some(oldest) {
                break;
            }

            let count = mode.page.min(total - done);
            let fetched = |n| syncing(done + n);
            let mut older = server.older(before, count, oldest, fetched).await?;
            cache.backfill(folder, &older)?;
            (progress.written)();
            oldest = older.iter().map(|new| new.row.uid).min().unwrap_or(oldest);
            changes.new.append(&mut older);
            (before, done) = (before - count, done + count);
        }

        Ok(changes)
    }
}

/// New mail by UID range, expunges over the cached range, then flags.
/// `cached` is ascending and not empty.
async fn update(
    server: &mut ImapSession,
    examined: &Examined,
    known: SyncState,
    cached: &[Uid],
    reported: Reported,
) -> Result<Changes, Error> {
    let (first, last) = (cached[0], cached[cached.len() - 1]);
    let new = if examined.state.uid_next.is_some() && examined.state.uid_next == known.uid_next {
        Vec::new()
    } else {
        server.since_uid(last.next()).await?
    };

    let older = u32::try_from(new.len()).map_or(0, |new| examined.exists.saturating_sub(new));
    let expunged = expunged(server, older, cached).await?;
    let flags = match (known.highest_modseq, examined.state.highest_modseq) {
        (Some(before), Some(now)) if before == now => Vec::new(),
        (Some(before), Some(_)) => server.flags(first, last, Some(before)).await?,
        _ => server.flags(first, last, None).await?,
    };

    Ok(Changes::update(reported, new, expunged, flags))
}

/// The cached UIDs gone from the server. `older` counts the server's
/// Messages up to the newest cached one.
async fn expunged(server: &mut ImapSession, older: u32, cached: &[Uid]) -> Result<Vec<Uid>, Error> {
    let (first, last) = (cached[0], cached[cached.len() - 1]);
    // No UID is ever assigned inside the cached range, so when the server
    // holds as many Messages from `first` on as the Cache does, none is gone.
    if let Some(sequence) = server.sequence_number(first).await?
        && usize::try_from(older.saturating_sub(sequence - 1)) == Ok(cached.len())
    {
        return Ok(Vec::new());
    }

    let present = server.uids(first, last).await?;
    let gone: Vec<_> = cached
        .iter()
        .copied()
        .filter(|uid| !present.contains(uid))
        .collect();
    tracing::info!("{} Messages expunged", gone.len());
    Ok(gone)
}
