use crate::{
    cache::Cache,
    domain::body_key::BodyKey,
    domain::folder::Role,
    domain::label_change::LabelChange,
    domain::uid::Uid,
    mail::changes::move_changes::resync,
    mail::imap::{ImapSession, Mode, OpenFolder},
    mail::role_folder,
    mail::sync::Error,
    mail::update::Update,
};

/// How many Messages one `UID SEARCH` names.
const AT_ONCE: usize = 50;

/// Stores every Label change the Cache queues for the server, through All
/// Mail (ADR 0049). A refused one is dropped, and the Labels read again.
pub async fn send(
    server: &mut ImapSession,
    cache: &Cache,
    send: &impl Fn(Update),
) -> Result<(), Error> {
    let pending = cache.pending_labels()?;
    if pending.is_empty() {
        return Ok(());
    }

    let all_mail = role_folder::find(server, cache, Role::All, send).await?;
    // Opened anew: an open from before may lack the newest Messages.
    let open = match &all_mail {
        Some(folder) => server.reopen(folder, Mode::Select).await?,
        None => None,
    };

    let Some(mut open) = open else {
        tracing::warn!("no All Mail: {} Label changes taken back", pending.len());
        cache.labels_refused(&pending, &[])?;
        send(Update::NoFolder(Role::All));
        send(Update::Inbox);
        return Ok(());
    };

    let uids = uids(&mut open, &pending).await?;
    let uid = |key| uids.iter().find(|(of, _)| *of == key).map(|&(_, uid)| uid);
    let (mut refused, mut landed) = (Vec::new(), Vec::new());
    for group in pending.chunk_by(|a, b| (&a.label, a.added) == (&b.label, b.added)) {
        let (found, gone): (Vec<_>, Vec<_>) =
            group.iter().cloned().partition(|c| uid(c.key).is_some());
        refused.extend(gone);
        let Some(LabelChange { label, added, .. }) = found.first() else {
            continue;
        };

        let folder = label.folder();
        let on: Vec<Uid> = found.iter().filter_map(|c| uid(c.key)).collect();
        match open.store_label(&on, folder, *added).await {
            Err(error) if error.refusal().is_some() => {
                tracing::warn!("storing {folder} was refused: {error}");
                refused.extend(found);
                continue;
            }
            stored => stored?,
        }

        cache.labels_sent(&found)?;
        if *added {
            landed.push(folder.clone());
        }
    }

    if !refused.is_empty() {
        let named: Vec<Uid> = refused.iter().filter_map(|c| uid(c.key)).collect();
        take_back(&mut open, cache, &refused, &named).await?;
    }

    for folder in &landed {
        resync(server, cache, folder).await?;
    }

    send(Update::Inbox);
    Ok(())
}

/// Each Message of `changes` with its UID in `open`; one gone is left out.
async fn uids(
    open: &mut OpenFolder<'_>,
    changes: &[LabelChange],
) -> Result<Vec<(BodyKey, Uid)>, Error> {
    let mut keys: Vec<BodyKey> = changes.iter().map(|change| change.key).collect();
    keys.sort_unstable_by_key(|key| key.get());
    keys.dedup();
    let mut found = Vec::new();
    for some in keys.chunks(AT_ONCE) {
        found.extend(open.uids_of(some).await?);
    }

    Ok(found)
}

/// Drops `refused` for the Labels the server has on `uids`, the Messages of
/// it still there.
async fn take_back(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    refused: &[LabelChange],
    uids: &[Uid],
) -> Result<(), Error> {
    tracing::warn!("{} Label changes taken back", refused.len());
    let told = if uids.is_empty() {
        Vec::new()
    } else {
        match open.labels(uids).await {
            Err(error) if error.refusal().is_some() => Vec::new(),
            told => told?,
        }
    };

    cache.labels_refused(refused, &told)?;
    Ok(())
}
