use std::time::Duration;

use crate::{
    cache::Cache, domain::folder_name::FolderName, domain::uid::Uid, mail::cached_uids,
    mail::imap::ImapSession, mail::passes::body_index::BodyPass, mail::passes::envelope_pass,
    mail::passes::folder_pass::FolderPass, mail::passes::index_progress::IndexProgress,
    mail::passes::label_sync::LabelSync, mail::passes::refetch::Refetch, mail::passes::sent_pass,
    mail::passes::snippets, mail::poll::Poll, mail::sync::Error, mail::update::Update,
};

/// How long the fetch connection goes without a request before the pass
/// over Sent and each step over envelopes, so the first Preview never
/// waits on one.
const QUIET: Duration = Duration::from_secs(1);

/// How often an indexed Cache is looked at again for bodies new mail brought.
const RECHECK: Duration = Duration::from_secs(5);

/// What the fetch connection does while no request waits, a step at a
/// time, so a request that comes meanwhile goes next.
pub struct SpareWork {
    /// Rows of this Folder below this UID still wait for their Snippets.
    snippets_below: Option<(FolderName, Uid)>,
    /// The pass over Sent, once per connection.
    sent_due: bool,
    refetch: Refetch,
    /// The long passes, after Sent's, take turns a step each: every Folder
    /// whole into the Cache, the bodies the index lacks, every envelope for
    /// the Correspondents, and the Labels changed on the server.
    folders: FolderPass,
    bodies: BodyPass,
    envelopes_due: bool,
    labels: LabelSync,
    recheck: Poll,
    turn: Turn,
    progress: IndexProgress,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Folders,
    Bodies,
    Envelopes,
    Labels,
}

impl Turn {
    /// Every turn once, this one first.
    const fn in_order(self) -> [Self; 4] {
        let (second, third) = (self.after(), self.after().after());
        [self, second, third, third.after()]
    }

    const fn after(self) -> Self {
        match self {
            Self::Folders => Self::Bodies,
            Self::Bodies => Self::Envelopes,
            Self::Envelopes => Self::Labels,
            Self::Labels => Self::Folders,
        }
    }
}

/// The step `SpareWork` takes next.
enum Work {
    Snippets,
    Sent,
    Refetch,
    Long(Turn),
    /// No pass is due: a look for bodies new mail brought.
    Recheck,
}

impl SpareWork {
    pub fn new() -> Self {
        Self {
            snippets_below: None,
            sent_due: true,
            refetch: Refetch::new(),
            folders: FolderPass::new(),
            bodies: BodyPass::new(),
            envelopes_due: true,
            labels: LabelSync::new(),
            recheck: Poll::new(RECHECK),
            turn: Turn::Folders,
            progress: IndexProgress::new(),
        }
    }

    /// Notes whether the last work found its Folder renumbered, and tells of
    /// each Folder cached anew since, by either connection, which may have
    /// forgotten a Label too.
    pub fn look(
        &mut self,
        server: &ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<(), Error> {
        for folder in cache.take_refetched() {
            self.refetch.refetched(&folder);
            self.folders.refetched(&folder);
            self.bodies.refetched(&folder);
            // The rows first: the bodies asked for next are theirs.
            send(Update::Inbox);
            send(Update::Refetched(folder));
        }

        self.labels.look(cache)?;
        self.refetch.look(server, cache)
    }

    pub fn reconnected(&mut self) {
        self.refetch.reconnected();
        self.bodies.reconnected();
        self.labels.reconnected();
    }

    /// How long to wait for a request before the next step.
    pub fn patience(&self, cache: &Cache) -> Duration {
        match self.next(cache) {
            Work::Snippets
            | Work::Refetch
            | Work::Long(Turn::Folders | Turn::Bodies | Turn::Labels) => Duration::ZERO,
            Work::Sent | Work::Long(Turn::Envelopes) => QUIET,
            Work::Recheck => self.recheck.left().min(self.labels.left()),
        }
    }

    /// A Backfill of `folder` left its rows below `below` without Snippets.
    pub fn backfilled(&mut self, folder: FolderName, below: Option<Uid>) {
        // The higher bound keeps an earlier page's uncut rows in.
        self.snippets_below = match (self.snippets_below.take(), below) {
            (Some((same, earlier)), Some(below)) if same == folder => {
                Some((same, earlier.max(below)))
            }
            (kept, None) => kept,
            (_, Some(below)) => Some((folder, below)),
        };
    }

    /// Snippets a Backfill left, else the pass over Sent, else a renumbered
    /// Folder, else every Folder's newest page, else the first due long pass
    /// from `turn` on.
    fn next(&self, cache: &Cache) -> Work {
        if self.snippets_below.is_some() {
            return Work::Snippets;
        }

        if self.sent_due {
            return Work::Sent;
        }

        if self.refetch.due(cache) {
            return Work::Refetch;
        }

        if self.folders.opening() {
            return Work::Long(Turn::Folders);
        }

        let due = |turn| match turn {
            Turn::Folders => self.folders.due(),
            Turn::Bodies => self.bodies.due(),
            Turn::Envelopes => self.envelopes_due,
            Turn::Labels => self.labels.due(),
        };

        self.turn
            .in_order()
            .into_iter()
            .find(|&turn| due(turn))
            .map_or(Work::Recheck, Work::Long)
    }

    pub async fn step(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<(), Error> {
        match self.next(cache) {
            Work::Snippets => {
                let Some((folder, below)) = &self.snippets_below else {
                    return Ok(());
                };

                let written = || send(Update::Inbox);
                let more = match cached_uids::examine(server, cache, folder, &[*below]).await? {
                    Ok(mut open) => {
                        snippets::batch(&mut open, cache, folder, Some(*below), written).await?
                    }
                    Err(_) => false,
                };

                if !more {
                    self.snippets_below = None;
                }

                return Ok(());
            }
            Work::Sent => {
                self.sent_due = false;
                return sent_pass::read(server, cache, send).await;
            }
            Work::Refetch => {
                self.refetch.step(server, cache).await?;
            }
            Work::Long(turn) => {
                self.turn = turn.after();
                match turn {
                    Turn::Folders => {
                        self.folders.step(server, cache, send).await?;
                        self.bodies.wake();
                    }
                    Turn::Bodies => self.bodies.step(server, cache, send).await?,
                    Turn::Envelopes => {
                        self.envelopes_due = envelope_pass::step(server, cache, send).await?;
                    }
                    Turn::Labels => self.labels.step(server, cache, send).await?,
                }
            }
            Work::Recheck => {
                self.recheck.restart();
                self.bodies.wake();
                self.bodies.step(server, cache, send).await?;
            }
        }

        let walked = self.folders.walked();
        if self.folders.due() || self.bodies.due() {
            self.progress.tell(cache, walked, send)
        } else {
            self.progress.tell_now(cache, walked, send)
        }
    }
}
