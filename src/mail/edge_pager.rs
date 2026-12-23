//! Pages of a Folder's Messages just below the oldest cached row, by
//! sequence number: a first fetch's (ADR 0040) and a Backfill's alike.

use crate::{
    cache::{Cache, Changes, Edge, Reported},
    domain::folder_name::FolderName,
    domain::new_message::NewMessage,
    domain::uid::Uid,
    mail::imap::{ImapSession, Mode, OpenFolder},
    mail::status::Status,
    mail::sync::{Error, Progress, ResyncMode},
};

/// How a page below the cached edge ended.
pub struct Page {
    /// The edge's oldest UID, when rows were written below it.
    pub below: Option<Uid>,
    /// The oldest cached UID when the server has nothing older, or nothing
    /// a page can reach now: the Folder or its oldest cached Message is
    /// gone or renumbered. `None` too when the rows moved meanwhile: ask again.
    pub nothing_below: Option<Uid>,
}

/// Whether `folder` may be paged now: not while its first fetch writes its
/// pages, which bring the rows below.
pub fn may_page(cache: &Cache, folder: &FolderName) -> bool {
    !cache.in_first_fetch(folder)
}

/// Writes the `size` Messages of `folder` just older than every cached one;
/// `progress` follows it, `done` of `total`.
pub async fn page(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    size: u32,
    progress: impl Fn(u32, u32),
) -> Result<Page, Error> {
    let edge = cache.edge(folder)?.filter(|_| may_page(cache, folder));
    let Some(edge) = edge else {
        return Ok(Page {
            below: None,
            nothing_below: None,
        });
    };

    let unreachable = Page {
        below: None,
        nothing_below: Some(edge.oldest),
    };

    // A fresh EXAMINE, so the sequence numbers below are this moment's.
    let Some(mut open) = server.reopen(folder, Mode::Examine).await? else {
        return Ok(unreachable);
    };

    // A renumbered Folder is refetched next, which forgets this answer; an
    // oldest row the server lost is the IDLE connection's to remove.
    if !open.uids_hold(edge.uid_validity) {
        return Ok(unreachable);
    }

    let before = match open.sequence_number(edge.oldest).await? {
        Some(before) if before > 1 => before,
        _ => return Ok(unreachable),
    };

    let total = (before - 1).min(size);
    progress(0, total);
    let below = CachedEdge {
        cache,
        folder,
        edge,
    };

    let fetched = |done| progress(done, total);
    let Some(older) = below.page(&mut open, before, size, fetched).await? else {
        return Ok(Page {
            below: None,
            nothing_below: None,
        });
    };

    tracing::info!("backfilled {} older Messages", older.len());
    let oldest = older.iter().map(|new| new.row.uid).min();
    let more = OpenFolder::more_before(before, size);
    Ok(Page {
        below: Some(edge.oldest),
        nothing_below: (!more).then(|| oldest.unwrap_or(edge.oldest)),
    })
}

/// A first fetch of the open `folder`: the newest `mode.window` Messages,
/// `mode.page` at a time.
pub struct First<'a> {
    pub folder: &'a FolderName,
    pub mode: ResyncMode,
    pub progress: Progress<'a>,
}

impl First<'_> {
    /// Writes the newest page in place of every cached row, with the state
    /// the open saw, then each older page below it.
    pub async fn fetch(
        self,
        open: &mut OpenFolder<'_>,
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
            open.newest(exists, done, syncing).await?
        };

        let mut changes = Changes::replacing(reported, newest);
        cache.replace(folder, &changes)?;
        (progress.written)();
        // Plain `FETCH`es alone between the pages, so no `EXPUNGE` renumbers them.
        let mut before = exists + 1 - done;
        while done < total {
            // Read with no await since this fetch's last write: the edge it left.
            let Some(edge) = cache.edge(folder)? else {
                break;
            };

            let below = CachedEdge {
                cache,
                folder,
                edge,
            };

            let count = mode.page.min(total - done);
            let fetched = |n| syncing(done + n);
            let Some(mut older) = below.page(open, before, count, fetched).await? else {
                break;
            };

            (progress.written)();
            changes.new.append(&mut older);
            (before, done) = (before - count, done + count);
        }

        Ok(changes)
    }
}

/// The cached edge of `folder`, which a page is written below.
struct CachedEdge<'a> {
    cache: &'a Cache,
    folder: &'a FolderName,
    edge: Edge,
}

impl CachedEdge<'_> {
    /// Writes up to `count` Messages just before sequence number `before`.
    /// `None`, with nothing written, once the edge moved: another first fetch
    /// replaced the rows, and a page below them would leave a gap (ADR 0008).
    async fn page(
        &self,
        open: &mut OpenFolder<'_>,
        before: u32,
        count: u32,
        progress: impl Fn(u32),
    ) -> Result<Option<Vec<NewMessage>>, Error> {
        let Self {
            cache,
            folder,
            edge,
        } = *self;

        let moved = || tracing::info!("the rows of {folder} moved under a page: none written");
        if cache.edge(folder)? != Some(edge) {
            moved();
            return Ok(None);
        }

        let older = open.older(before, count, edge.oldest, progress).await?;
        if !cache.add_below(folder, edge, &older)? {
            moved();
            return Ok(None);
        }

        Ok(Some(older))
    }
}
