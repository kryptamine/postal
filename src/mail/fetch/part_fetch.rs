use crate::{
    domain::message_ref::MessageRef,
    mail::fetch::unfetched::Unfetched,
    mail::imap::{self, ImapSession, OpenFolder},
    mail::sync::Error,
};

pub const NOT_HELD: &str = "the server no longer has it";
pub const FOLDER_GONE: &str = "its Folder is gone";

/// `fetch` once the Folder of `message` is open. A refusal, or the Folder
/// gone, is why the part will not come; only another failure is returned.
pub async fn of_message<T>(
    server: &mut ImapSession,
    message: &MessageRef,
    fetch: impl AsyncFnOnce(&mut OpenFolder<'_>) -> Result<T, imap::Error>,
) -> Result<Result<T, Unfetched>, Error> {
    let Some(mut open) = server.open_holding(&message.folder, &[message.uid]).await? else {
        return Ok(Err(Unfetched::Failed(FOLDER_GONE.to_owned())));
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
