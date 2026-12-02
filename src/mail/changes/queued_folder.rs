use crate::{
    cache::Cache,
    domain::folder_name::FolderName,
    mail::imap::{ImapSession, Mode, OpenFolder},
    mail::sync::Error,
};

/// Selects `folder` for the UIDs the Cache queued in it; `None` once the
/// server no longer has it, or under a new UIDVALIDITY, as the UIDs name
/// other Messages then.
pub async fn select<'a>(
    server: &'a mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
) -> Result<Option<OpenFolder<'a>>, Error> {
    let Some(open) = server.open(folder, Mode::Select).await? else {
        return Ok(None);
    };

    let known = cache.state(folder)?;
    if known.is_some_and(|known| !open.uids_hold(known.uid_validity)) {
        tracing::warn!("{folder} has a new UIDVALIDITY");
        return Ok(None);
    }

    Ok(Some(open))
}
