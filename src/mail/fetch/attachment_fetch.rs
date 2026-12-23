use crate::{
    cache::Cache, domain::body_key::BodyKey, domain::folder_name::FolderName,
    domain::message_ref::MessageRef, mail::fetch::part_fetch, mail::fetch::unfetched::Unfetched,
    mail::imap::ImapSession, mail::sync::Error, mail::update::Update,
};

/// An attachment wanted, by its place among its Message's.
#[derive(Clone)]
pub struct AttachmentRequest {
    pub message: MessageRef,
    /// Tells `message` from another its UID may come to name.
    pub body_key: BodyKey,
    pub index: usize,
}

/// How fetching one attachment ended: its decoded bytes, else why they
/// will not come.
pub struct AttachmentFetched {
    pub message: MessageRef,
    pub index: usize,
    pub bytes: Result<Vec<u8>, Unfetched>,
}

/// Fetches the part `request` names and tells `send`; it is never cached
/// (docs/adr/0024-the-preview-fetches-text-parts.md). Only a failure other
/// than a refusal is returned.
pub async fn fetch(
    server: &mut ImapSession,
    cache: &Cache,
    request: &AttachmentRequest,
    renumbered: &mut Vec<FolderName>,
    send: &impl Fn(Update),
) -> Result<(), Error> {
    let AttachmentRequest {
        message,
        body_key,
        index,
    } = request;
    let index = *index;
    let wanted = (message, *body_key);
    let uid = message.uid;
    let fetched = part_fetch::of_message(server, cache, wanted, renumbered, async |open| {
        open.attachment(uid, index).await
    });

    let bytes = fetched
        .await?
        .and_then(|bytes| bytes.ok_or_else(|| Unfetched::Failed(part_fetch::NOT_HELD.to_owned())));

    send(Update::Attachment(AttachmentFetched {
        message: message.clone(),
        index,
        bytes,
    }));
    Ok(())
}
