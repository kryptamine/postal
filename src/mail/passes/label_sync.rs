use std::time::Duration;

use crate::{
    cache::{Cache, KnownLabels},
    domain::folder::Role,
    domain::uid::Uid,
    mail::imap::{ImapSession, Mode, OpenFolder},
    mail::poll::Poll,
    mail::role_folder,
    mail::sync::Error,
    mail::update::Update,
};

/// Messages per step: a Preview asked for meanwhile waits on one page.
const PAGE: usize = 200;

/// How often All Mail is asked which Labels changed: IDLE tells of none.
const EVERY: Duration = Duration::from_mins(2);

/// Keeps the Labels of a Gmail Account current through All Mail, a page a
/// step: ADR 0049.
pub struct LabelSync {
    poll: Poll,
    round: Option<Round>,
}

/// The Messages whose Labels are still to read.
struct Round {
    /// Ascending: the newest are read first.
    uids: Vec<Uid>,
    uid_validity: u32,
    /// Up to which the Labels are known once all are read.
    modseq: u64,
    /// Whether it reads every Message, and so goes on after a restart.
    first: bool,
}

impl LabelSync {
    pub fn new() -> Self {
        Self {
            poll: Poll::set_by("POSTAL_LABEL_POLL", EVERY),
            round: None,
        }
    }

    /// How long until it is due; zero once it is.
    pub fn left(&self) -> Duration {
        if self.round.is_some() {
            Duration::ZERO
        } else {
            self.poll.left()
        }
    }

    pub fn due(&self) -> bool {
        self.left().is_zero()
    }

    pub fn reconnected(&mut self) {
        self.round = None;
        self.poll.expire();
    }

    pub async fn step(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<(), Error> {
        let under_way = self.round.take();
        if under_way.is_none() {
            self.poll.restart();
        }

        match self.read(under_way, server, cache, send).await {
            // Asked again next round: a reconnect would only be refused anew.
            Err(Error::Imap(error)) if error.refusal().is_some() => {
                tracing::warn!("reading Labels was refused: {error}");
                Ok(())
            }
            read => read,
        }
    }

    /// Reads a page of the round `under_way`, else begins one if the Labels
    /// changed. What is left of it stays in `self.round`.
    async fn read(
        &mut self,
        under_way: Option<Round>,
        server: &mut ImapSession,
        cache: &Cache,
        send: &impl Fn(Update),
    ) -> Result<(), Error> {
        if !server.gmail() {
            return Ok(());
        }

        let Some(folder) = role_folder::find(server, cache, Role::All, send).await? else {
            return Ok(());
        };

        // A fresh EXAMINE, for this moment's mod-sequence.
        let Some(mut open) = server.reopen(&folder, Mode::Examine).await? else {
            return Ok(());
        };

        let known = cache
            .known_labels()?
            .filter(|known| known.folder == *folder.as_str() && open.uids_hold(known.uid_validity));
        let mut round =
            if let Some(round) = under_way.filter(|round| open.uids_hold(round.uid_validity)) {
                round
            } else {
                let Some(round) = begin(&mut open, known.as_ref()).await? else {
                    return Ok(());
                };

                // A long list is a wait of its own: a request goes next.
                if round.uids.len() > PAGE {
                    self.round = Some(round);
                    return Ok(());
                }

                round
            };

        let page = round.uids.split_off(round.uids.len().saturating_sub(PAGE));
        let read = if page.is_empty() {
            Vec::new()
        } else {
            open.labels(&page).await?
        };

        let done = round.uids.is_empty();
        let reached = KnownLabels {
            folder: folder.to_string(),
            uid_validity: open.state.uid_validity,
            modseq: match known {
                Some(known) if !round.first && !done => known.modseq,
                _ => round.modseq,
            },
            below: page.first().copied().filter(|_| round.first && !done),
        };

        if cache.write_known_labels(&reached, &read)? {
            send(Update::Inbox);
        }

        if !done {
            self.round = Some(round);
        } else if round.first {
            tracing::info!("read the Labels of every Message of {folder}");
            // What changed since it began comes next.
            self.poll.expire();
        }

        Ok(())
    }
}

/// The round that brings the Labels from those `known` to the server's;
/// `None` when nothing changed.
async fn begin(
    open: &mut OpenFolder<'_>,
    known: Option<&KnownLabels>,
) -> Result<Option<Round>, Error> {
    let Some(now) = open.state.highest_modseq else {
        return Ok(None);
    };

    let below = known.and_then(|known| known.below);
    Ok(match known {
        Some(known) if below.is_none() && known.modseq == now => None,
        Some(known) if below.is_none() => Some(Round {
            uids: open.changed_since(known.modseq).await?,
            uid_validity: open.state.uid_validity,
            modseq: now,
            first: false,
        }),
        _ => {
            let mut uids = open.uids_from(Uid::new(1)).await?;
            uids.retain(|&uid| below.is_none_or(|below| uid < below));
            Some(Round {
                uids,
                uid_validity: open.state.uid_validity,
                // From before its first page: what changes while the rest
                // is read is asked for after.
                modseq: known.map_or(now, |known| known.modseq),
                first: true,
            })
        }
    })
}
