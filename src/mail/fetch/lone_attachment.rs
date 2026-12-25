use crate::{
    account::config::Config,
    account::sign_in::SignIn,
    cache::OnServer,
    mail::cached_uids::Unreached,
    mail::fetch::part_fetch,
    mail::imap::{Error, ImapSession, Mode},
};

/// The attachment at `index` of the Message `held`, decoded, on a connection
/// of its own; it opens the Folder read-only and writes no Cache. The inner
/// error says why it will not come.
pub async fn fetch(
    config: &Config,
    sign_in: &SignIn,
    held: &OnServer,
    index: usize,
) -> Result<Result<Vec<u8>, &'static str>, Error> {
    let mut server = ImapSession::connect(config, sign_in).await?;
    let opened = server.open(&held.message.folder, Mode::Examine).await?;
    let Some(mut open) = opened else {
        return Ok(Err(Unreached::Gone.reason()));
    };

    if !held
        .uid_validity
        .is_some_and(|cached| open.uids_hold(cached))
    {
        return Ok(Err(Unreached::Renumbered.reason()));
    }

    let bytes = open.attachment(held.message.uid, index).await?;
    Ok(bytes.ok_or(part_fetch::NOT_HELD))
}
