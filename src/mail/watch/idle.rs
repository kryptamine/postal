use std::time::Duration;

use chrono::{DateTime, Utc};

use crate::{
    cache::{Cache, Changes, Reported, Written},
    domain::folder_name::FolderName,
    domain::folder_name::INBOX,
    domain::new_message::NewMessage,
    mail::changes::queued::{send_changes, send_outbox},
    mail::fetch::thread_fetch,
    mail::imap::{ImapSession, OpenFolder, Pushed},
    mail::outbox::outbox_flush::Sender,
    mail::passes::snippets,
    mail::steering::{Asked, Steering},
    mail::sync::{self, Error},
    mail::update::Update,
    mail::watch::folder_list,
    mail::watch::inbox_poll::InboxPoll,
    mail::watch::sequence_numbers::SequenceNumbers,
    mail::watch::tell::Tell,
};

/// How long one `IDLE` lasts before it is ended and sent again: a server
/// may drop a client idle for 30 minutes (RFC 2177), and a quiet
/// connection hides a dead one.
const PERIOD: Duration = Duration::from_secs(10 * 60);

/// Resyncs the Folder `steering` follows, then keeps its Cache live and sends
/// the Outbox until the screen stops asking; IDLE gives way to each ask (ADR
/// 0008), and to a `STATUS` of the Inbox while another Folder shows (ADR 0025).
pub async fn listen(
    mut server: ImapSession,
    cache: &Cache,
    steering: &mut Steering,
    sender: Sender<'_>,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<(), Error> {
    let Some(mut asked) = steering.take() else {
        return Ok(());
    };

    // What the last connection or run left in the Outbox.
    asked.send = true;

    // Before the resync, so it reads the flags they set and the moves they made.
    send_changes(&mut server, cache, tell.send).await?;
    let mut sequence = shown(&mut server, cache, steering, tell).await?;
    // What came during the resync and the Snippets goes first.
    let mut pushed = server.pushed();
    let mut poll = InboxPoll::new();
    loop {
        // Another Folder opened since: what the server announces is its own.
        asked.switched |= server.resume(sequence.opening()).is_none();

        // Ahead of a switch, while the shown Folder is still open.
        if std::mem::take(&mut asked.changes) {
            send_changes(&mut server, cache, tell.send).await?;
            pushed.extend(server.pushed());
            continue;
        }

        if std::mem::take(&mut asked.send) {
            // A resync of the shown Folder shows a Message accepted in Sent.
            asked.switched |= send_outbox(&mut server, cache, sender, tell.send).await?;
            pushed.extend(server.pushed());
            continue;
        }

        // The switch goes first, so `STATUS` never reaches the selected Folder.
        if std::mem::take(&mut asked.switched) {
            sequence = shown(&mut server, cache, steering, tell).await?;
            pushed = server.pushed();
            continue;
        }

        if std::mem::take(&mut asked.list) {
            if !folder_list::refresh(&mut server, cache, &steering.folder, tell.send).await? {
                gone(steering, tell.send);
                asked.switched = true;
            }

            pushed.extend(server.pushed());
            continue;
        }

        if let Some(id) = asked.thread.take() {
            thread_fetch::fetch(&mut server, cache, id, tell.send).await?;
            continue;
        }

        if pushed.is_empty() {
            let held = sender.outbox.next_hold();
            let wait = poll.wait(&steering.folder, idle_for(held));
            (server, pushed) = idle(server, cache, steering, wait, tell).await?;
            let Some(more) = steering.take() else {
                return Ok(());
            };

            asked = more;
            asked.send |= sends(&asked, sender, held);
            continue;
        }

        if let Some(why) = resync_for(cache, &steering.folder, &sequence, &pushed)? {
            tracing::info!("{why}: resyncing");
            sequence = shown(&mut server, cache, steering, tell).await?;
            pushed = server.pushed();
            continue;
        }

        let written = take_in(&mut server, cache, &mut sequence, pushed, tell).await?;
        asked.switched |= written == Written::Renumbered;
        pushed = server.pushed();
    }
}

/// Writes what `pushed` changed in the Folder of `sequence` to the Cache,
/// with the Snippets of new rows.
async fn take_in(
    server: &mut ImapSession,
    cache: &Cache,
    sequence: &mut SequenceNumbers,
    pushed: Vec<Pushed>,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<Written, Error> {
    let send = tell.send;
    let Some(mut open) = server.resume(sequence.opening()) else {
        return Ok(Written::Done);
    };

    let Some(changes) = changes(&mut open, cache, sequence, pushed).await? else {
        return Ok(Written::Done);
    };

    let folder = sequence.folder();
    if cache.apply(folder, &changes)? == Written::Renumbered {
        return Ok(Written::Renumbered);
    }

    tracing::debug!(
        "IDLE: {} new, {} expunged, {} flag changes",
        changes.new.len(),
        changes.expunged.len(),
        changes.flags.len()
    );
    // The screen hears of new rows once their Snippets are in, so each shows whole.
    let cut =
        !changes.new.is_empty() && snippets::batch(&mut open, cache, folder, None, || {}).await?;
    arrived(tell, folder, &changes.new);
    send(Update::Inbox);
    if cut {
        snippets::fetch(&mut open, cache, folder, None, || send(Update::Inbox)).await?;
    }

    Ok(Written::Done)
}

/// Resyncs the Folder `steering` follows; back to the Inbox when it is gone.
async fn shown(
    server: &mut ImapSession,
    cache: &Cache,
    steering: &mut Steering,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<SequenceNumbers, Error> {
    let folder = steering.folder.clone();
    if folder != *FolderName::inbox() {
        if let Some(sequence) = resynced(server, cache, &folder, tell).await? {
            return Ok(sequence);
        }

        cache.remove_folder(&folder)?;
        gone(steering, tell.send);
    }

    resync_inbox(server, cache, tell).await
}

/// As `resynced`, of the Inbox, which every server has (RFC 3501 5.1).
async fn resync_inbox(
    server: &mut ImapSession,
    cache: &Cache,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<SequenceNumbers, Error> {
    let inbox = FolderName::inbox();
    let resynced = resynced(server, cache, inbox, tell).await?;
    resynced.ok_or_else(|| Error::Gone(inbox.clone()))
}

/// Whether the Outbox goes next, after an IDLE that ended on `asked`; a
/// hold that ran out, `held`, is sent though another ask ended it.
fn sends(asked: &Asked, sender: Sender<'_>, held: Option<DateTime<Utc>>) -> bool {
    let due = held.is_some_and(|until| until <= Utc::now());
    due || (asked.quiet() && sender.outbox.count() > 0)
}

/// How long one `IDLE` may last: until the Message `held` is due, if sooner.
fn idle_for(held: Option<DateTime<Utc>>) -> Duration {
    let left = |until: DateTime<Utc>| (until - Utc::now()).to_std().unwrap_or_default();
    held.map_or(PERIOD, |until| left(until).min(PERIOD))
}

/// IDLEs on the shown Folder for `wait` at most, until the server
/// announces a change or the screen asks; with no `wait`, the Inbox is due
/// a look instead: gives it that and returns at once, leaving it open.
async fn idle(
    mut server: ImapSession,
    cache: &Cache,
    steering: &mut Steering,
    wait: Option<Duration>,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<(ImapSession, Vec<Pushed>), Error> {
    let Some(period) = wait else {
        poll_inbox(&mut server, cache, tell).await?;
        return Ok((server, Vec::new()));
    };

    Ok(server.idle(period, steering.asking()).await?)
}

/// Resyncs the Inbox when `STATUS` says it is not as the Cache last saw it.
async fn poll_inbox(
    server: &mut ImapSession,
    cache: &Cache,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<(), Error> {
    let inbox = FolderName::inbox();
    let Some(known) = cache.state(inbox)? else {
        return Ok(());
    };

    let (next, exists) = server.uid_next_and_count_in(inbox).await?;
    let moved = next.is_some() && next != known.uid_next;
    // Gmail only predicts UIDNEXT, which may lag a delivery the count has.
    if moved || cache.exists(inbox)? != Some(exists) {
        tracing::info!("the Inbox changed: resyncing it");
        resync_inbox(server, cache, tell).await?;
    }

    Ok(())
}

fn arrived(tell: Tell<'_, impl Fn(Update)>, folder: &FolderName, new: &[NewMessage]) {
    let arrived = tell.arrivals.of(folder, new);
    if !arrived.is_empty() {
        (tell.send)(Update::Arrived(arrived));
    }
}

/// The Folder `steering` follows is no longer on the server.
fn gone(steering: &mut Steering, send: &impl Fn(Update)) {
    let folder = std::mem::replace(&mut steering.folder, INBOX.into());
    send(Update::FolderGone(folder));
}

/// Why `pushed` cannot be read against `sequence`; `None` when it can.
fn resync_for(
    cache: &Cache,
    folder: &FolderName,
    sequence: &SequenceNumbers,
    pushed: &[Pushed],
) -> Result<Option<&'static str>, Error> {
    if pushed.iter().any(|p| matches!(p, Pushed::Lost)) {
        return Ok(Some("IDLE announcements were dropped"));
    }

    if cache.renumbered(folder, sequence.uid_validity())? {
        return Ok(Some("the Folder was refetched under a new UIDVALIDITY"));
    }

    // Rows the fetch connection added below the numbered ones take this
    // connection's own SELECT to number.
    let backfilled = matches!(
        (cache.oldest_uid(folder)?, sequence.oldest()),
        (Some(cached), Some(numbered)) if cached < numbered
    );
    Ok(backfilled.then_some("older Messages were backfilled"))
}

/// Resyncs `folder` and cuts its Snippets; numbers the cached UIDs as the
/// resync's `SELECT` did. `None` when the server no longer has it.
async fn resynced(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    tell: Tell<'_, impl Fn(Update)>,
) -> Result<Option<SequenceNumbers>, Error> {
    let send = tell.send;
    let written = || send(Update::Inbox);
    // Selected, not examined, so a Mark Read can be stored: ADR 0011.
    let resynced = sync::resync(
        server,
        cache,
        folder,
        sync::SELECTED,
        sync::Progress {
            report: tell.report,
            written: &written,
        },
    );
    let Some(sync::Resynced {
        mut open,
        new,
        replaced,
        oldest,
    }) = resynced.await?
    else {
        return Ok(None);
    };

    // Cached anew, old mail comes back as new rows.
    arrived(tell, folder, if replaced { &[] } else { &new });
    send(Update::Inbox);
    snippets::fetch(&mut open, cache, folder, None, || send(Update::Inbox)).await?;
    let uids = cache.uids(folder)?;
    Ok(Some(SequenceNumbers::new(
        open.opening,
        open.state.uid_validity,
        oldest,
        uids,
    )))
}

/// The rows of the Folder of `sequence` that `pushed` changes, plus the
/// Unread count; `None` before the first resync has written the Folder.
async fn changes(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    sequence: &mut SequenceNumbers,
    pushed: Vec<Pushed>,
) -> Result<Option<Changes>, Error> {
    let Some(state) = cache.state(sequence.folder())? else {
        return Ok(None);
    };

    let (mut grew, mut expunged, mut flags) = (false, Vec::new(), Vec::new());
    // In order: each `EXPUNGE` renumbers the Messages after it.
    for pushed in pushed {
        match pushed {
            Pushed::Exists(exists) => grew |= sequence.grew(exists),
            Pushed::Expunge(number) => expunged.extend(sequence.expunge(number)),
            Pushed::Flags {
                sequence: number,
                uid,
                flags: pushed,
            } => flags.extend(
                uid.or_else(|| sequence.uid(number))
                    .map(|uid| (uid, pushed)),
            ),
            // `listen` resyncs instead of reading these.
            Pushed::Lost => {}
        }
    }

    let new = if grew {
        let first = sequence.next_uid();
        let new = open.since_uid(first).await?;
        sequence.extend(new.iter().map(|m| m.row.uid));
        // The fetch saw these flags later than any announcement did.
        flags.retain(|&(uid, _)| uid < first);
        new
    } else {
        Vec::new()
    };

    // `state` is left as the resync saw it, so the next one asks for all since.
    let reported = Reported::new(state, sequence.exists(), open.unread_count().await?);
    Ok(Some(Changes::update(reported, new, expunged, flags)))
}
