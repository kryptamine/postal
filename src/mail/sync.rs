use crate::{
    cache::{self, Cache, Changes, Reported, Written},
    domain::folder_name::FolderName,
    domain::new_message::NewMessage,
    domain::sync_state::SyncState,
    domain::uid::Uid,
    mail::connection::outage::Outage,
    mail::edge_pager,
    mail::imap::{self, ImapSession, Mode, OpenFolder},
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
    #[error("the server no longer has {0}")]
    Gone(FolderName),
    #[error("{0} was opened again during its resync")]
    Reopened(FolderName),
}

impl Error {
    /// Why the connection's work stopped; a fresh connection starts it over.
    pub fn outage(&self) -> Outage {
        match self {
            Self::Imap(source) => source.outage().unwrap_or(Outage::Failed),
            Self::Cache(_) | Self::Gone(_) | Self::Reopened(_) => Outage::Failed,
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

/// What a resync tells as it goes: `report` says `Updating`, follows a first
/// fetch, then says `Live`; `written` follows each page that fetch writes.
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

pub struct Resynced<'a> {
    pub open: OpenFolder<'a>,
    pub new: Vec<NewMessage>,
    /// Whether `new` took the place of every cached row: a first fetch, or
    /// one after a UIDVALIDITY change.
    pub replaced: bool,
    /// The oldest cached Message with its sequence number, as the open
    /// numbered it; `None` with none cached.
    pub oldest: Option<(Uid, u32)>,
}

/// Brings the Cache up to the server's `folder`; `None` when the server no
/// longer has it. A first fetch writes a page at a time (ADR 0040), any
/// other resync in one transaction.
pub async fn resync<'a>(
    server: &'a mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    mode: ResyncMode,
    progress: Progress<'_>,
) -> Result<Option<Resynced<'a>>, Error> {
    (progress.report)(Status::Updating);
    let (brought, opening) = loop {
        let Some(open) = server.reopen(folder, mode.open).await? else {
            return Ok(None);
        };

        let opening = open.opening.clone();
        // None written: the other connection refetched the Folder meanwhile,
        // under a UIDVALIDITY this open may not have.
        if let Some(brought) = bring(open, cache, folder, mode, progress).await? {
            break (brought, opening);
        }
    };

    (progress.report)(Status::Live);
    // Borrowed again past the loop; `None` here would read as a Folder gone.
    let open = server
        .resume(&opening)
        .ok_or_else(|| Error::Reopened(folder.clone()))?;
    Ok(Some(Resynced {
        open,
        new: brought.new,
        replaced: brought.replaced,
        oldest: brought.oldest,
    }))
}

/// A `Resynced` without its open.
struct Brought {
    new: Vec<NewMessage>,
    replaced: bool,
    oldest: Option<(Uid, u32)>,
}

/// Writes what the server's `folder` has over the Cache; `None` when the
/// write was refused.
async fn bring(
    mut open: OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    mode: ResyncMode,
    progress: Progress<'_>,
) -> Result<Option<Brought>, Error> {
    let unread = open.unread_count().await?;
    let reported = Reported::new(open.state, open.exists, unread);
    let known = cache.state(folder)?;
    let cached = cache.uids(folder)?;
    if let Some(known) = known.filter(|known| open.uids_hold(known.uid_validity))
        && !cached.is_empty()
    {
        let (changes, sequence) = update(&mut open, known, &cached, reported).await?;
        if cache.apply(folder, &changes)? == Written::Renumbered {
            return Ok(None);
        }

        let oldest = match sequence {
            Some(sequence) => Some((cached[0], sequence)),
            // Gone: no command says where the rest stand as the open saw them.
            None => oldest(&open, cache, folder)?,
        };

        return Ok(Some(Brought {
            new: changes.new,
            replaced: false,
            oldest,
        }));
    }

    if let Some(known) = known.filter(|known| !open.uids_hold(known.uid_validity)) {
        tracing::info!(
            "UIDVALIDITY of {folder} changed from {} to {}: refetching it",
            known.uid_validity,
            open.state.uid_validity
        );
    }

    let first = edge_pager::First {
        folder,
        mode,
        progress,
    };

    let new = first.fetch(&mut open, cache, reported).await?;
    // It takes the newest of the open's count, by sequence number.
    let sequence = open.exists.saturating_sub(mode.window) + 1;
    let oldest = new.iter().map(|new| new.row.uid).min();
    Ok(Some(Brought {
        new,
        replaced: true,
        oldest: oldest.map(|uid| (uid, sequence)),
    }))
}

/// The oldest cached Message with the sequence number the open gave it,
/// counted down from the newest the open saw: those below its UIDNEXT.
fn oldest(
    open: &OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
) -> Result<Option<(Uid, u32)>, Error> {
    let uids = cache.uids(folder)?;
    let next = open.state.uid_next;
    let counted = uids
        .iter()
        .filter(|&&uid| next.is_none_or(|next| uid < next))
        .count();
    let counted = u32::try_from(counted).unwrap_or(u32::MAX);
    Ok(uids
        .first()
        .map(|&oldest| (oldest, open.exists.saturating_sub(counted) + 1)))
}

/// New mail by UID range, expunges over the cached range, then flags, with
/// the sequence number of the oldest cached Message, `None` when it is gone.
/// `cached` is ascending and not empty.
async fn update(
    open: &mut OpenFolder<'_>,
    known: SyncState,
    cached: &[Uid],
    reported: Reported,
) -> Result<(Changes, Option<u32>), Error> {
    let (first, last) = (cached[0], cached[cached.len() - 1]);
    let oldest = open.sequence_number(first).await?;
    // The server's Messages from `first` on; `None` when `first` is gone.
    let held = oldest
        .map(|sequence| open.exists.saturating_sub(sequence - 1))
        .map(|held| usize::try_from(held).unwrap_or(usize::MAX));
    // Gmail only predicts UIDNEXT, which may lag a delivery: more Messages
    // from `first` on than the Cache holds are new mail all the same.
    let grown = held.is_some_and(|held| held > cached.len());
    let moved = open.state.uid_next.is_none() || open.state.uid_next != known.uid_next;
    let new = if moved || grown {
        open.since_uid(last.next()).await?
    } else {
        Vec::new()
    };

    // No UID is ever assigned inside the cached range, so when the server
    // holds as many Messages there as the Cache does, none is gone.
    let intact = held.is_some_and(|held| held.saturating_sub(new.len()) == cached.len());
    let expunged = if intact {
        Vec::new()
    } else {
        expunged(open, cached).await?
    };

    let flags = match (known.highest_modseq, open.state.highest_modseq) {
        (Some(before), Some(now)) if before == now => Vec::new(),
        (Some(before), Some(_)) => open.flags(first, last, Some(before)).await?,
        _ => open.flags(first, last, None).await?,
    };

    Ok((Changes::update(reported, new, expunged, flags), oldest))
}

/// The cached UIDs gone from the server.
async fn expunged(open: &mut OpenFolder<'_>, cached: &[Uid]) -> Result<Vec<Uid>, Error> {
    let present = open.uids(cached[0], cached[cached.len() - 1]).await?;
    let gone: Vec<_> = cached
        .iter()
        .copied()
        .filter(|uid| !present.contains(uid))
        .collect();
    tracing::info!("{} Messages expunged", gone.len());
    Ok(gone)
}
