use crate::{
    cache::{Cache, FolderFlags},
    domain::flag::Flag,
    domain::uid::Uid,
    mail::cached_uids,
    mail::imap::ImapSession,
    mail::sync::Error,
};

/// Stores every flag change the Cache holds for the server, selecting each
/// Folder it is in. A refused change is dropped and only logged, as are
/// those of a Folder gone or with new UIDs.
pub async fn send(server: &mut ImapSession, cache: &Cache) -> Result<(), Error> {
    for queued in cache.pending_flags()? {
        let FolderFlags {
            folder,
            uid_validity,
            changes,
        } = queued;

        let Ok(mut open) = cached_uids::select(server, cache, &folder, uid_validity).await? else {
            tracing::warn!("{} flag changes in {folder} dropped", changes.len());
            cache.flags_sent(&folder, &changes)?;
            continue;
        };

        for flag in [Flag::Seen, Flag::Answered] {
            for added in [true, false] {
                let uids: Vec<Uid> = changes
                    .iter()
                    .filter(|c| c.flag == flag && c.added == added)
                    .map(|c| c.uid)
                    .collect();
                if uids.is_empty() {
                    continue;
                }

                match open.store(&uids, flag, added).await {
                    Err(error) if error.refusal().is_some() => {
                        tracing::warn!("storing flags in {folder} was refused: {error}");
                    }
                    result => result?,
                }
            }
        }

        cache.flags_sent(&folder, &changes)?;
    }

    Ok(())
}
