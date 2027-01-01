use std::collections::HashSet;

use async_imap::imap_proto::{AttributeValue, MailboxDatum, Response, SectionPath};

use super::{
    Error, Moved, Pushed, attachments, attributes, bodies, body_plan, gmail_labels, inline_parts,
    moved_uids, new_messages,
    opening::Opening,
    origin::Origin,
    session::{Examined, ImapSession},
    tagged,
    uid_set::uid_set,
};
use crate::{
    domain::body_key::BodyKey, domain::correspondence::Correspondence, domain::flag,
    domain::folder_name::FolderName, domain::inline_image::InlineImage,
    domain::message_flags::MessageFlags, domain::message_labels::MessageLabels,
    domain::new_message::NewMessage, domain::sync_state::SyncState, domain::thread_id::ThreadId,
    domain::uid::Uid,
};

const ENVELOPE_ITEMS: &str = "(UID INTERNALDATE ENVELOPE)";

/// A Folder as one open left it, borrowing the session: a command on its
/// Messages cannot reach a Folder no longer open. Its counts are those the
/// open saw, which a later command may have changed.
pub struct OpenFolder<'a> {
    server: &'a mut ImapSession,
    pub exists: u32,
    pub state: SyncState,
    pub opening: Opening,
}

impl<'a> OpenFolder<'a> {
    pub(super) fn new(server: &'a mut ImapSession, examined: Examined) -> Self {
        let Examined {
            exists,
            state,
            opening,
        } = examined;
        Self {
            server,
            exists,
            state,
            opening,
        }
    }

    /// Whether UIDs read under `uid_validity` still name this Folder's
    /// Messages: the server renumbers them all when it changes.
    pub const fn uids_hold(&self, uid_validity: u32) -> bool {
        self.state.uid_validity == uid_validity
    }

    /// Adds `flag` to `uids` of this Folder, or removes it.
    pub async fn store(
        &mut self,
        uids: &[Uid],
        flag: flag::Flag,
        added: bool,
    ) -> Result<(), Error> {
        // SILENT: the server need not echo the flags just set.
        let sign = if added { '+' } else { '-' };
        let query = format!("{sign}FLAGS.SILENT ({})", flag.name());
        // What other clients changed may come along: it goes to `pushed`.
        let command = format!("UID STORE {} {query}", uid_set(uids));
        self.run(command, |_| false).await?;
        tracing::info!("stored {query} on {} Messages", uids.len());
        Ok(())
    }

    /// Puts Gmail's Label of the Folder named `label` on `uids`, or takes it
    /// off. In that Folder itself Gmail says `OK` and does nothing.
    pub async fn store_label(
        &mut self,
        uids: &[Uid],
        label: &FolderName,
        added: bool,
    ) -> Result<(), Error> {
        let sign = if added { '+' } else { '-' };
        let (set, name) = (uid_set(uids), quoted(label.as_str()));
        let command = format!("UID STORE {set} {sign}X-GM-LABELS ({name})");
        self.run(command, |_| false).await?;
        tracing::info!("stored {sign}{label} on {} Messages", uids.len());
        Ok(())
    }

    /// Moves `uids` of this Folder to the Folder named `to`, and
    /// returns each move the server named.
    pub async fn move_to(&mut self, uids: &[Uid], to: &FolderName) -> Result<Vec<Moved>, Error> {
        let (set, to) = (uid_set(uids), quoted(to.as_str()));
        let command = if self.server.listed.moves {
            "MOVE"
        } else {
            "COPY"
        };
        let mut moved = Vec::new();
        let command = format!("UID {command} {set} {to}");
        self.run(command, |response| moved_uids::read(response, &mut moved))
            .await?;
        if !self.server.listed.moves {
            // The copy, flag and expunge a `MOVE` stands for (RFC 6851 3.3).
            let command = format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)");
            self.run(command, |_| false).await?;
            if self.server.listed.uidplus {
                self.run(format!("UID EXPUNGE {set}"), |_| false).await?;
            } else {
                // A plain `EXPUNGE` would also take what another client flagged.
                tracing::warn!("no UIDPLUS: {} Messages left flagged \\Deleted", uids.len());
            }
        }

        tracing::info!("moved {} Messages", uids.len());
        Ok(moved)
    }

    /// Erases `uids` of this Folder for good; false, and nothing
    /// sent, without UIDPLUS, as a plain `EXPUNGE` takes what others flagged.
    pub async fn erase(&mut self, uids: &[Uid]) -> Result<bool, Error> {
        if !self.server.listed.uidplus {
            return Ok(false);
        }

        let set = uid_set(uids);
        let command = format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)");
        self.run(command, |_| false).await?;
        self.run(format!("UID EXPUNGE {set}"), |_| false).await?;
        tracing::info!("erased {} Messages", uids.len());
        Ok(true)
    }

    /// As `move_to`, leaving `uids` where they are: on Gmail, a label added.
    pub async fn copy_to(&mut self, uids: &[Uid], to: &FolderName) -> Result<Vec<Moved>, Error> {
        let command = format!("UID COPY {} {}", uid_set(uids), quoted(to.as_str()));
        let mut copied = Vec::new();
        self.run(command, |response| moved_uids::read(response, &mut copied))
            .await?;
        tracing::info!("copied {} Messages", uids.len());
        Ok(copied)
    }

    /// Whether Messages are left before the `count` just before sequence
    /// number `before`.
    pub const fn more_before(before: u32, count: u32) -> bool {
        before.saturating_sub(count) > 1
    }

    /// The newest `count` of the `exists` Messages, by sequence number;
    /// `progress` gets how many have come so far, now and then.
    pub async fn newest(
        &mut self,
        exists: u32,
        count: u32,
        progress: impl Fn(u32),
    ) -> Result<Vec<NewMessage>, Error> {
        let first = exists.saturating_sub(count.saturating_sub(1)).max(1);
        let command = format!("FETCH {first}:* {}", self.server.items);
        let messages = self.rows(command, progress).await?;
        tracing::info!("fetched the newest {} Messages", messages.len());
        Ok(messages)
    }

    /// Up to `count` Messages just before sequence number `before`, by
    /// sequence number, but none at or past UID `below`, which the Cache may
    /// hold already. `progress` as for `newest`.
    pub async fn older(
        &mut self,
        before: u32,
        count: u32,
        below: Uid,
        progress: impl Fn(u32),
    ) -> Result<Vec<NewMessage>, Error> {
        let Some(range) = range_before(before, count) else {
            return Ok(Vec::new());
        };

        let command = format!("FETCH {range} {}", self.server.items);
        let mut messages = self.rows(command, progress).await?;
        messages.retain(|m| m.row.uid < below);
        tracing::info!("fetched {} older Messages", messages.len());
        Ok(messages)
    }

    pub async fn since_uid(&mut self, first: Uid) -> Result<Vec<NewMessage>, Error> {
        let command = format!("UID FETCH {first}:* {}", self.server.items);
        let mut messages = self.rows(command, |_| {}).await?;
        // `first:*` always matches the last Message, even below `first`.
        messages.retain(|m| m.row.uid >= first);
        tracing::info!("fetched {} new Messages", messages.len());
        Ok(messages)
    }

    /// As `older`, with nothing but each Message's UID and addresses read.
    pub async fn envelopes_before(
        &mut self,
        before: u32,
        count: u32,
    ) -> Result<Vec<(Uid, Correspondence)>, Error> {
        let Some(range) = range_before(before, count) else {
            return Ok(Vec::new());
        };

        let command = format!("FETCH {range} {ENVELOPE_ITEMS}");
        Ok(addressed(self.rows(command, |_| {}).await?, Uid::new(0)))
    }

    /// As `since_uid`, with nothing but each Message's UID and addresses read.
    pub async fn envelopes_since(
        &mut self,
        first: Uid,
    ) -> Result<Vec<(Uid, Correspondence)>, Error> {
        let command = format!("UID FETCH {first}:* {ENVELOPE_ITEMS}");
        // `first:*` always matches the last Message, even below `first`.
        Ok(addressed(self.rows(command, |_| {}).await?, first))
    }

    /// The Labels of these UIDs; a UID gone is left out. Gmail alone tells
    /// them.
    pub async fn labels(&mut self, uids: &[Uid]) -> Result<Vec<MessageLabels>, Error> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }

        let command = format!("UID FETCH {} (UID X-GM-MSGID X-GM-LABELS)", uid_set(uids));
        let folder = self.opening.folder().clone();
        let mut messages = Vec::new();
        self.answered(command, |_, answer| {
            messages.extend(attributes::gmail_id(answer).map(|id| MessageLabels {
                body_key: BodyKey::of_gmail(id),
                labels: gmail_labels::read(answer, &folder),
            }));
        })
        .await?;
        tracing::info!("fetched Labels of {} Messages", messages.len());
        Ok(messages)
    }

    /// The UIDs of the Messages changed after this CONDSTORE mod-sequence,
    /// ascending.
    pub async fn changed_since(&mut self, modseq: u64) -> Result<Vec<Uid>, Error> {
        let mut changed = Vec::new();
        let command = format!("UID FETCH 1:* (UID) (CHANGEDSINCE {modseq})");
        self.answered(command, |_, answer| {
            changed.extend(attributes::uid(answer));
        })
        .await?;
        changed.sort_unstable();
        changed.dedup();
        Ok(changed)
    }

    /// The Messages with these UIDs; a UID gone is left out.
    pub async fn by_uid(&mut self, uids: &[Uid]) -> Result<Vec<NewMessage>, Error> {
        let command = format!("UID FETCH {} {}", uid_set(uids), self.server.items);
        let messages = self.rows(command, |_| {}).await?;
        tracing::info!("fetched {} Messages by UID", messages.len());
        Ok(messages)
    }

    /// The UIDs of this Folder's Messages in Gmail's Thread `id`.
    pub async fn thread(&mut self, id: ThreadId) -> Result<Vec<Uid>, Error> {
        self.search(&format!("X-GM-THRID {id}")).await
    }

    /// Gmail's Messages `keys` with their UIDs in this Folder; one that it
    /// does not hold is left out.
    pub async fn uids_of(&mut self, keys: &[BodyKey]) -> Result<Vec<(BodyKey, Uid)>, Error> {
        let Some(criteria) = any_of(keys) else {
            return Ok(Vec::new());
        };

        let uids = self.search(&criteria).await?;
        let mut found = Vec::new();
        if uids.is_empty() {
            return Ok(found);
        }

        // A search tells which UIDs match, not which Message each is.
        let command = format!("UID FETCH {} (UID X-GM-MSGID)", uid_set(&uids));
        self.answered(command, |_, answer| {
            let named = attributes::gmail_id(answer).zip(attributes::uid(answer));
            found.extend(named.map(|(id, uid)| (BodyKey::of_gmail(id), uid)));
        })
        .await?;
        Ok(found)
    }

    /// `None` when no Message has this UID any more.
    pub async fn sequence_number(&mut self, uid: Uid) -> Result<Option<u32>, Error> {
        let mut found = None;
        self.answered(format!("UID FETCH {uid} UID"), |sequence, answer| {
            if attributes::uid(answer) == Some(uid) {
                found = Some(sequence);
            }
        })
        .await?;
        Ok(found)
    }

    /// Whether an `EXPUNGE` came since the open: the Messages after it are
    /// no longer numbered as the open saw them.
    pub fn told_expunge(&mut self) -> bool {
        Pushed::queued(&self.server.session, &mut self.server.pending);
        self.server
            .pending
            .iter()
            .any(|pushed| matches!(pushed, Pushed::Expunge(_)))
    }

    /// The UIDs in `first..=last` still in the Folder.
    pub async fn uids(&mut self, first: Uid, last: Uid) -> Result<HashSet<Uid>, Error> {
        // `RETURN (ALL)` is out of reach, as for the Unread count:
        // see docs/adr/0004-unread-count-by-uid-search.md.
        let found = self.search(&format!("UID {first}:{last}")).await?;
        Ok(found.into_iter().collect())
    }

    /// Every UID in the Folder from `first` on, ascending.
    pub async fn uids_from(&mut self, first: Uid) -> Result<Vec<Uid>, Error> {
        let mut found = self.search(&format!("UID {first}:*")).await?;
        // `first:*` always matches the last Message, even below `first`.
        found.retain(|&uid| uid >= first);
        found.sort_unstable();
        Ok(found)
    }

    pub async fn undeleted(&mut self, uids: &[Uid]) -> Result<Vec<Uid>, Error> {
        self.search(&format!("UID {} UNDELETED", uid_set(uids)))
            .await
    }

    /// The flags per UID in `first..=last`; with `changed_since`, only for the
    /// Messages whose flags changed after that CONDSTORE mod-sequence.
    pub async fn flags(
        &mut self,
        first: Uid,
        last: Uid,
        changed_since: Option<u64>,
    ) -> Result<Vec<(Uid, MessageFlags)>, Error> {
        let items = changed_since.map_or_else(
            || "(UID FLAGS)".to_owned(),
            |modseq| format!("(UID FLAGS) (CHANGEDSINCE {modseq})"),
        );
        let mut flags = Vec::new();
        let command = format!("UID FETCH {first}:{last} {items}");
        self.answered(command, |_, answer| {
            flags.extend(attributes::uid(answer).zip(attributes::flags(answer)));
        })
        .await?;
        tracing::info!("fetched flags of {} Messages", flags.len());
        Ok(flags)
    }

    /// Unread Messages in the whole Folder.
    pub async fn unread_count(&mut self) -> Result<usize, Error> {
        // async-imap cannot parse ESEARCH, so `RETURN (COUNT)` is out of reach:
        // see docs/adr/0004-unread-count-by-uid-search.md.
        Ok(self.search("UNSEEN").await?.len())
    }

    /// The first `octets` of part `section` of each of `uids`, as sent; a
    /// UID the server did not answer for is left out.
    pub async fn text_parts(
        &mut self,
        uids: &[Uid],
        section: &str,
        octets: u32,
    ) -> Result<Vec<(Uid, Vec<u8>)>, Error> {
        let path = SectionPath::Part(
            section.split('.').filter_map(|n| n.parse().ok()).collect(),
            None,
        );
        // PEEK, or the server would mark every Message seen.
        let items = format!("(BODY.PEEK[{section}]<0.{octets}>)");
        let mut parts = Vec::new();
        let command = format!("UID FETCH {} {items}", uid_set(uids));
        self.answered(command, |_, answer| {
            let part = attributes::section(answer, &path).map(<[u8]>::to_vec);
            parts.extend(attributes::uid(answer).zip(part));
        })
        .await?;
        Ok(parts)
    }

    /// Each of `uids` as the Preview needs it, its header and text parts in
    /// MIME; a UID the server did not answer for is left out.
    pub async fn bodies(&mut self, uids: &[Uid]) -> Result<Vec<(Uid, Vec<u8>)>, Error> {
        bodies::fetch(&mut self.server.session, &mut self.server.pending, uids).await
    }

    /// The attachment at `index` of `uid`, in the order the Message's
    /// attachments are listed, decoded; `None` when there is none.
    pub async fn attachment(&mut self, uid: Uid, index: usize) -> Result<Option<Vec<u8>>, Error> {
        let mut part = None;
        let command = format!("UID FETCH {uid} (UID BODYSTRUCTURE)");
        self.answered(command, |_, answer| {
            if attributes::uid(answer) == Some(uid) {
                part = attributes::structure(answer)
                    .and_then(|structure| attachments::part(structure, index));
            }
        })
        .await?;
        let Some((path, encoding)) = part else {
            return Ok(None);
        };

        let items = format!("(UID BODY.PEEK[{}])", body_plan::section(&path));
        let path = SectionPath::Part(path, None);
        let mut raw = None;
        self.answered(format!("UID FETCH {uid} {items}"), |_, answer| {
            if attributes::uid(answer) == Some(uid) {
                raw = attributes::section(answer, &path).map(|raw| encoding.decode(raw));
            }
        })
        .await?;
        tracing::info!("fetched attachment {index} of {uid}");
        Ok(raw)
    }

    /// The parts of `uid` whose `Content-ID` is one of `ids`, decoded; those
    /// the Message lacks are left out.
    pub async fn inline_images(
        &mut self,
        uid: Uid,
        ids: &[String],
    ) -> Result<Vec<InlineImage>, Error> {
        let mut parts = Vec::new();
        let command = format!("UID FETCH {uid} (UID BODYSTRUCTURE)");
        self.answered(command, |_, answer| {
            if attributes::uid(answer) == Some(uid) {
                parts = attributes::structure(answer)
                    .map_or_default(|structure| inline_parts::find(structure, ids));
            }
        })
        .await?;
        if parts.is_empty() {
            return Ok(Vec::new());
        }

        let sections: Vec<_> = parts
            .iter()
            .map(|part| format!("BODY.PEEK[{}]", body_plan::section(&part.path)))
            .collect();
        let command = format!("UID FETCH {uid} (UID {})", sections.join(" "));
        let mut images = Vec::new();
        self.answered(command, |_, answer| {
            if attributes::uid(answer) != Some(uid) {
                return;
            }

            for part in &parts {
                let path = SectionPath::Part(part.path.clone(), None);
                if let Some(raw) = attributes::section(answer, &path) {
                    images.push(InlineImage {
                        id: part.id.clone(),
                        kind: part.kind.clone(),
                        bytes: part.encoding.decode(raw),
                    });
                }
            }
        })
        .await?;
        tracing::info!("fetched {} inline images of {uid}", images.len());
        Ok(images)
    }

    /// `command`, a `FETCH` of the session's items, read by hand.
    async fn rows(
        &mut self,
        command: String,
        progress: impl Fn(u32),
    ) -> Result<Vec<NewMessage>, Error> {
        let origin = Origin {
            folder: self.opening.folder(),
            uid_validity: self.state.uid_validity,
            email: &self.server.email,
        };

        new_messages::fetch(
            &mut self.server.session,
            &mut self.server.pending,
            command,
            origin,
            progress,
        )
        .await
    }

    /// `command` by `tagged::run`, which leaves the rest of what the server says
    /// to `pushed`.
    async fn run(
        &mut self,
        command: String,
        take: impl FnMut(&Response<'_>) -> bool,
    ) -> Result<(), Error> {
        tagged::run(
            &mut self.server.session,
            &mut self.server.pending,
            command,
            take,
        )
        .await
    }

    /// A `UID FETCH`: `each` gets every `FETCH` answer, sequence number first.
    async fn answered(
        &mut self,
        command: String,
        mut each: impl FnMut(u32, &[AttributeValue<'_>]),
    ) -> Result<(), Error> {
        self.run(command, |response| {
            let Response::Fetch(sequence, attributes) = response else {
                return false;
            };

            each(*sequence, attributes);
            true
        })
        .await
    }

    /// The UIDs a `UID SEARCH` of `criteria` matches, ascending.
    async fn search(&mut self, criteria: &str) -> Result<Vec<Uid>, Error> {
        let mut found = Vec::new();
        self.run(format!("UID SEARCH {criteria}"), |response| {
            let Response::MailboxData(MailboxDatum::Search(uids)) = response else {
                return false;
            };

            found.extend(uids.iter().copied().map(Uid::new));
            true
        })
        .await?;
        found.sort_unstable();
        Ok(found)
    }
}

/// The search for any of Gmail's Messages `keys`; `None` for none. IMAP's
/// `OR` takes two, so it halves them, to nest no deeper than it must.
fn any_of(keys: &[BodyKey]) -> Option<String> {
    if let [key] = keys {
        return Some(format!("X-GM-MSGID {}", key.get().cast_unsigned()));
    }

    let (left, right) = keys.split_at(keys.len() / 2);
    Some(format!("OR {} {}", any_of(left)?, any_of(right)?))
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The UID and addresses of each of `rows` from `first` on.
fn addressed(rows: Vec<NewMessage>, first: Uid) -> Vec<(Uid, Correspondence)> {
    rows.into_iter()
        .filter(|m| m.row.uid >= first)
        .map(|m| (m.row.uid, m.correspondence))
        .collect()
}

/// The sequence range of up to `count` Messages just before `before`;
/// `None` when no Message is.
fn range_before(before: u32, count: u32) -> Option<String> {
    let last = before.checked_sub(1).filter(|&last| last > 0)?;
    let first = before.saturating_sub(count).max(1);
    Some(format!("{first}:{last}"))
}
