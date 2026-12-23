use crate::{
    cache::Cache,
    domain::folder_name::FolderName,
    domain::message_ref::MessageRef,
    mail::cached_uids,
    mail::fetch::unfetched::Unfetched,
    mail::imap::{self, ImapSession, OpenFolder},
    mail::sync::Error,
};

pub const NOT_HELD: &str = "the server no longer has it";

/// `fetch` once the Folder of `message` is open. A refusal, or its UID
/// unreached, is why the part will not come; only another failure is returned.
pub async fn of_message<T>(
    server: &mut ImapSession,
    cache: &Cache,
    message: &MessageRef,
    renumbered: &mut Vec<FolderName>,
    fetch: impl AsyncFnOnce(&mut OpenFolder<'_>) -> Result<T, imap::Error>,
) -> Result<Result<T, Unfetched>, Error> {
    let uids = [message.uid];
    let opened = cached_uids::examine(server, cache, &message.folder, &uids, renumbered).await?;
    let mut open = match opened {
        Ok(open) => open,
        Err(why) => return Ok(Err(Unfetched::Failed(why.reason().to_owned()))),
    };

    let error = match fetch(&mut open).await {
        Ok(part) => return Ok(Ok(part)),
        Err(error) => error,
    };

    let Some(reason) = error.refusal() else {
        return Err(error.into());
    };

    Ok(Err(Unfetched::Failed(reason.to_owned())))
}
