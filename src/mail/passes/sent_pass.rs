use crate::{
    cache::{Cache, SentPass},
    domain::folder::Role,
    domain::uid::Uid,
    mail::imap::{ImapSession, Mode},
    mail::role_folder,
    mail::sync::Error,
    mail::update::Update,
};

/// The newest Messages of Sent the first pass reads, and one after a
/// UIDVALIDITY change.
const WINDOW: u32 = 1000;

/// Learns Correspondents from the envelopes of the Folder with the Sent
/// role newer than the last pass read; does nothing when no Folder has the
/// role or the server refused it.
pub async fn read(
    server: &mut ImapSession,
    cache: &Cache,
    send: &impl Fn(Update),
) -> Result<(), Error> {
    let Some(folder) = role_folder::find(server, cache, Role::Sent, send).await? else {
        return Ok(());
    };

    // A fresh EXAMINE, for this moment's UIDNEXT and count.
    let Some(mut open) = server.reopen(&folder, Mode::Examine).await? else {
        return Ok(());
    };

    let last = cache
        .sent_pass()?
        .filter(|pass| pass.folder == *folder.as_str() && open.uids_hold(pass.uid_validity))
        .map(|pass| pass.last_uid);
    let exists = open.exists;
    let mut read = match (last, open.state.uid_next) {
        (Some(last), Some(next)) if next <= last.next() => Vec::new(),
        (Some(last), _) => open.envelopes_since(last.next()).await?,
        (None, _) if exists == 0 => Vec::new(),
        (None, _) => {
            open.envelopes_before(exists.saturating_add(1), WINDOW)
                .await?
        }
    };

    // Each was sent by the Account, from whichever address: none of those
    // is a Correspondent, and all in `To` were written to.
    for (_, correspondence) in &mut read {
        correspondence.sent = true;
        correspondence.from.clear();
    }

    let last_uid = read.iter().map(|(uid, _)| *uid).max().max(last);
    let pass = SentPass {
        folder: folder.to_string(),
        uid_validity: open.state.uid_validity,
        last_uid: last_uid.unwrap_or(Uid::new(0)),
    };

    cache.write_sent_pass(&pass, &read)?;
    tracing::info!(
        "learnt Correspondents from {} Messages of {folder}",
        read.len()
    );
    Ok(())
}
