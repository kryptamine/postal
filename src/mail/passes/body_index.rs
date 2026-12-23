use std::time::{Duration, Instant};

use crate::{
    cache::{Cache, Indexed},
    domain::folder_name::FolderName,
    mail::cached_uids,
    mail::imap::ImapSession,
    mail::passes::snippet,
    mail::passes::snippets,
    mail::sync::Error,
    mail::update::Update,
};

/// Messages per batch: a Preview asked for meanwhile waits on one batch.
const BATCH: usize = 20;

/// The octets of a body indexed; what follows is mostly quoted history.
const OCTETS: u32 = 32 * 1024;

/// How long the pass rests once Gmail says the day's download is spent.
const OVER_QUOTA: Duration = Duration::from_secs(24 * 60 * 60);

/// The pass over the bodies the index lacks, a batch a step.
pub struct BodyPass {
    more: bool,
    resting_until: Option<Instant>,
    /// Folders whose UIDs did not reach their Messages: asked for first
    /// again, one would hold back the bodies of every other.
    unreached: Vec<FolderName>,
}

enum Batch {
    /// This many bodies.
    Indexed(usize),
    /// None: the UIDs of their Folder reach no Message, so it is skipped.
    Unreached,
    NoneLeft,
    OverQuota,
}

/// The Folders a batch adds to when their UIDs reach no Message.
struct Skipped<'a> {
    unreached: &'a mut Vec<FolderName>,
    renumbered: &'a mut Vec<FolderName>,
}

impl BodyPass {
    pub const fn new() -> Self {
        Self {
            more: true,
            resting_until: None,
            unreached: Vec::new(),
        }
    }

    pub fn due(&self) -> bool {
        self.more && !self.resting()
    }

    /// New rows were written: they may lack their bodies.
    pub const fn wake(&mut self) {
        self.more = true;
    }

    /// On a new connection, where a Folder refused before may open.
    pub fn reconnected(&mut self) {
        self.unreached.clear();
        self.wake();
    }

    /// `folder` is cached anew, under UIDs that reach its Messages.
    pub fn refetched(&mut self, folder: &FolderName) {
        self.unreached.retain(|unreached| unreached != folder);
        self.wake();
    }

    fn resting(&self) -> bool {
        self.resting_until
            .is_some_and(|until| Instant::now() < until)
    }

    pub async fn step(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        renumbered: &mut Vec<FolderName>,
        send: &impl Fn(Update),
    ) -> Result<(), Error> {
        if self.resting() {
            return Ok(());
        }

        let skipped = Skipped {
            unreached: &mut self.unreached,
            renumbered,
        };

        match batch(server, cache, BATCH, skipped, send).await? {
            Batch::Indexed(_) | Batch::Unreached => {}
            Batch::NoneLeft => self.more = false,
            Batch::OverQuota => self.resting_until = Some(Instant::now() + OVER_QUOTA),
        }

        Ok(())
    }
}

/// Indexes the bodies of the `count` newest Messages the index lacks, or of
/// all of them when fewer lack it.
pub async fn index_newest(
    server: &mut ImapSession,
    cache: &Cache,
    count: usize,
) -> Result<(), Error> {
    let mut left = count;
    // Each Folder was brought up to the server just before: none is refetched.
    let (mut unreached, mut renumbered) = (Vec::new(), Vec::new());
    while left > 0 {
        let skipped = Skipped {
            unreached: &mut unreached,
            renumbered: &mut renumbered,
        };

        match batch(server, cache, left.min(BATCH), skipped, &|_| {}).await? {
            Batch::Indexed(indexed) => left = left.saturating_sub(indexed),
            Batch::Unreached => {}
            Batch::NoneLeft | Batch::OverQuota => return Ok(()),
        }
    }

    Ok(())
}

/// Indexes the bodies of up to `limit` of the newest Messages whose body
/// the index lacks, a Folder at a time, cutting their Snippets too when missing.
async fn batch(
    server: &mut ImapSession,
    cache: &Cache,
    limit: usize,
    skipped: Skipped<'_>,
    send: &impl Fn(Update),
) -> Result<Batch, Error> {
    let Some((folder, pending)) = cache.unindexed_bodies(limit, skipped.unreached)? else {
        return Ok(Batch::NoneLeft);
    };

    let uids: Vec<_> = pending.iter().map(|p| p.uid).collect();
    let opened = cached_uids::examine(server, cache, &folder, &uids, skipped.renumbered);
    let Ok(mut open) = opened.await? else {
        skipped.unreached.push(folder);
        return Ok(Batch::Unreached);
    };

    let parts: Vec<_> = pending
        .iter()
        .filter_map(|p| p.part.as_ref().map(|part| (p.uid, part)))
        .collect();
    // A refused part is left out of `raw`, so its row is indexed without its
    // body rather than asked for again forever. Gmail's OVERQUOTA text names
    // bandwidth, which reads as a busy server, yet only a day brings it back.
    let raw = match snippets::parts(&mut open, &parts, OCTETS).await {
        Err(Error::Imap(error)) if error.over_quota() => {
            tracing::warn!("indexing bodies of {folder} was refused: {error}");
            return Ok(Batch::OverQuota);
        }
        raw => raw?,
    };

    let indexed: Vec<_> = pending
        .iter()
        .map(|p| {
            let fetched = p.part.as_ref().zip(raw.get(&p.uid));
            Indexed {
                uid: p.uid,
                key: p.key,
                text: fetched.map(|(part, bytes)| snippet::text(bytes, part)),
                snippet: fetched
                    .filter(|_| p.snippet_missing)
                    .map(|(part, bytes)| snippet::from_part(bytes, part)),
            }
        })
        .collect();
    cache.index_bodies(&folder, &indexed)?;
    tracing::info!("indexed {} bodies of {folder}", indexed.len());
    send(Update::Inbox);
    Ok(Batch::Indexed(indexed.len()))
}
