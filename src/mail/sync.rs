use crate::{
    cache::{self, Cache, Changes, Reported, Written},
    domain::folder_name::FolderName,
    domain::new_message::NewMessage,
    domain::sync_state::SyncState,
    domain::uid::Uid,
    mail::connection::outage::Outage,
    mail::edge_pager,
    mail::imap::{self, ImapSession, Mode, OpenFolder},
    mail::sequence_numbers::SequenceNumbers,
    mail::status::Status,
};

/// The first run, and a run after a UIDVALIDITY change, fetches this many of
/// the newest Messages.
const WINDOW: u32 = 500;

/// Messages per page of that first fetch: the Message List shows the first
/// page while the rest comes, and a dropped connection keeps those written.
const PAGE: u32 = 50;

/// Messages the Cache lacks asked for at once: a server may limit how long
/// a command naming them is.
const MISSED: usize = 500;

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
    pub sequence: SequenceNumbers,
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
    let brought = loop {
        let Some(mut open) = server.reopen(folder, mode.open).await? else {
            return Ok(None);
        };

        if let Some(brought) = bring(&mut open, cache, folder, mode, progress).await? {
            break brought;
        }

        tracing::info!("{folder} changed under its resync: starting over");
    };

    (progress.report)(Status::Live);
    let Brought {
        new,
        replaced,
        sequence,
    } = brought;
    // Borrowed again past the loop; `None` here would read as a Folder gone.
    let open = server
        .resume(sequence.opening())
        .ok_or_else(|| Error::Reopened(folder.clone()))?;
    Ok(Some(Resynced {
        open,
        new,
        replaced,
        sequence,
    }))
}

/// A `Resynced` without its open.
struct Brought {
    new: Vec<NewMessage>,
    replaced: bool,
    sequence: SequenceNumbers,
}

/// Writes what the server's `folder` has over the Cache; `None`, with
/// nothing written, when it takes a fresh open.
async fn bring(
    open: &mut OpenFolder<'_>,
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
        return update(open, cache, folder, (known, reported), &cached).await;
    }

    if let Some(known) = known.filter(|known| !open.uids_hold(known.uid_validity)) {
        tracing::info!(
            "UIDVALIDITY of {folder} changed from {} to {}: refetching it",
            known.uid_validity,
            open.state.uid_validity
        );
    }

    // The first fetch counts from the open's `EXISTS`.
    if open.told_expunge() {
        return Ok(None);
    }

    let first = edge_pager::First {
        folder,
        mode,
        progress,
    };

    let new = first.fetch(open, cache, reported).await?;
    let mut uids: Vec<_> = new.iter().map(|new| new.row.uid).collect();
    uids.sort_unstable();
    let sequence = SequenceNumbers::new(
        open.opening.clone(),
        open.state.uid_validity,
        uids.first().copied().unwrap_or(Uid::new(1)),
        // It takes the newest of the open's count, by sequence number.
        open.exists.saturating_sub(mode.window),
        uids,
    );

    Ok(Some(Brought {
        new,
        replaced: true,
        sequence,
    }))
}

/// The server's UIDs from the oldest cached one on tell what is gone, missed
/// and new, and number the Folder. `cached` is ascending and not empty. `None`,
/// with nothing written, when it takes a fresh open.
async fn update(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    (known, reported): (SyncState, Reported),
    cached: &[Uid],
) -> Result<Option<Brought>, Error> {
    let (first, last) = (cached[0], cached[cached.len() - 1]);
    let mut held = open.uids_from(first).await?;
    let older = match held.first() {
        Some(&uid) => match open.sequence_number(uid).await? {
            Some(sequence) => sequence - 1,
            // Expunged since the search.
            None => return Ok(None),
        },
        None => open.exists,
    };

    let new = if held.last().is_some_and(|&newest| newest > last) {
        open.since_uid(last.next()).await?
    } else {
        Vec::new()
    };

    let within = held.partition_point(|&uid| uid <= last);
    let missed = missed(open, &lacking(&held[..within], cached)).await?;
    let flags = match (known.highest_modseq, open.state.highest_modseq) {
        (Some(before), Some(now)) if before == now => Vec::new(),
        (Some(before), Some(_)) => open.flags(first, last, Some(before)).await?,
        _ => open.flags(first, last, None).await?,
    };

    let changes = Changes {
        reported,
        new,
        missed,
        expunged: lacking(cached, &held),
        flags,
    };

    // Before the write: `held` and the open may number the Folder apart.
    if open.told_expunge() || cache.apply(folder, &changes)? == Written::Renumbered {
        return Ok(None);
    }

    tracing::info!(
        "{} Messages expunged, {} missed",
        changes.expunged.len(),
        changes.missed.len()
    );
    // One delivered after the search is in `new` alone.
    held.extend(changes.new.iter().map(|new| new.row.uid));
    held.sort_unstable();
    held.dedup();
    Ok(Some(Brought {
        new: changes.new,
        replaced: false,
        sequence: SequenceNumbers::new(
            open.opening.clone(),
            open.state.uid_validity,
            first,
            older,
            held,
        ),
    }))
}

/// The `uids` that `others`, ascending, leaves out.
fn lacking(uids: &[Uid], others: &[Uid]) -> Vec<Uid> {
    uids.iter()
        .copied()
        .filter(|uid| others.binary_search(uid).is_err())
        .collect()
}

/// The Messages `uids` name, but for those flagged `\Deleted`: moved away
/// without UIDPLUS, a Message stays behind that way.
async fn missed(open: &mut OpenFolder<'_>, uids: &[Uid]) -> Result<Vec<NewMessage>, Error> {
    let mut missed = Vec::new();
    for uids in uids.chunks(MISSED) {
        let kept = open.undeleted(uids).await?;
        if !kept.is_empty() {
            missed.extend(open.by_uid(&kept).await?);
        }
    }

    Ok(missed)
}
