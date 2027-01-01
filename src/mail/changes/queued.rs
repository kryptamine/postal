use crate::{
    cache::Cache,
    mail::changes::flag_changes,
    mail::changes::label_changes,
    mail::changes::move_changes::{self, Leg},
    mail::fetch::thread_fetch,
    mail::imap::ImapSession,
    mail::outbox::outbox_flush::{self, Sender},
    mail::sync::Error,
    mail::update::Update,
};

/// Sends the flag changes, the moves and the Labels the Cache queues. Flags
/// go first, as a move would leave them behind, and a move out of a Label's
/// Folder before the Label goes, which would take the Message from there.
pub async fn send_changes(
    server: &mut ImapSession,
    cache: &Cache,
    send: &impl Fn(Update),
) -> Result<(), Error> {
    flag_changes::send(server, cache).await?;
    move_changes::send(server, cache, Leg::Within, send).await?;
    label_changes::send(server, cache, send).await?;
    move_changes::send(server, cache, Leg::OutOfAllMail, send).await
}

/// Sends the Outbox; true when SMTP accepted a Message. After one: its
/// `\Answered`, then the Thread it answers read again.
pub async fn send_outbox(
    server: &mut ImapSession,
    cache: &Cache,
    sender: Sender<'_>,
    send: &impl Fn(Update),
) -> Result<bool, Error> {
    let accepted = outbox_flush::flush(server, cache, sender, send).await?;
    if accepted.is_empty() {
        return Ok(false);
    }

    // Before the Thread is read, or its rows lose the `\Answered` just set.
    send_changes(server, cache, send).await?;
    // Gmail files the Reply in All Mail itself; the stack shows it from there.
    for id in accepted.into_iter().flatten() {
        thread_fetch::fetch(server, cache, id, send).await?;
    }

    Ok(true)
}
