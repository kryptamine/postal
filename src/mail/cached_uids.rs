//! A Folder opened for UIDs the Cache holds, which name its Messages only
//! under the UIDVALIDITY they were cached under.

use crate::{
    cache::Cache,
    domain::folder_name::FolderName,
    domain::uid::Uid,
    mail::imap::{ImapSession, Mode, OpenFolder},
    mail::sync::Error,
};

/// Why cached UIDs reach no Message.
#[derive(Clone, Copy)]
pub enum Unreached {
    /// The server no longer has the Folder, or refused to open it.
    Gone,
    /// The UIDs name other Messages now: the Folder has a new UIDVALIDITY.
    Renumbered,
}

impl Unreached {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::Gone => "its Folder is gone",
            Self::Renumbered => "the server renumbered its Folder",
        }
    }
}

/// Examines `folder` to read `uids`, which another connection may have told
/// of: the server answers nothing for a Message newer than this one's open,
/// so such a UID opens `folder` anew. `renumbered` takes `folder` when it
/// is, for the Folder pass to refetch.
pub async fn examine<'a>(
    server: &'a mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    uids: &[Uid],
    renumbered: &mut Vec<FolderName>,
) -> Result<Result<OpenFolder<'a>, Unreached>, Error> {
    let known = cache.state(folder)?.map(|state| state.uid_validity);
    let next = server
        .opened(folder, Mode::Examine)
        .and_then(|state| state.uid_next);
    let told = uids.iter().all(|&uid| next.is_some_and(|next| uid < next));
    let known = known.filter(|_| told);
    let Some(open) = open(server, folder, Mode::Examine, known).await? else {
        return Ok(Err(Unreached::Gone));
    };

    // The other connection may have refetched it since `known` was read.
    let known = cache.state(folder)?;
    if known.is_some_and(|known| !open.uids_hold(known.uid_validity)) {
        tracing::warn!("{folder} has a new UIDVALIDITY");
        if !renumbered.contains(folder) {
            renumbered.push(folder.clone());
        }

        return Ok(Err(Unreached::Renumbered));
    }

    Ok(Ok(open))
}

/// Selects `folder` to change Messages queued under `uid_validity`; with
/// none, nothing says their UIDs still name them. IDLE told this connection
/// of those past the open's UIDNEXT, so they open nothing anew.
pub async fn select<'a>(
    server: &'a mut ImapSession,
    folder: &FolderName,
    uid_validity: Option<u32>,
) -> Result<Result<OpenFolder<'a>, Unreached>, Error> {
    let Some(open) = open(server, folder, Mode::Select, uid_validity).await? else {
        return Ok(Err(Unreached::Gone));
    };

    if uid_validity.is_some_and(|queued| open.uids_hold(queued)) {
        Ok(Ok(open))
    } else {
        Ok(Err(Unreached::Renumbered))
    }
}

/// Opens `folder`, on the wire unless it is open under `uid_validity`: what
/// another connection cached may be newer than this one's open.
async fn open<'a>(
    server: &'a mut ImapSession,
    folder: &FolderName,
    mode: Mode,
    uid_validity: Option<u32>,
) -> Result<Option<OpenFolder<'a>>, Error> {
    let opened = server.opened(folder, mode).map(|state| state.uid_validity);
    let open = if opened.is_some() && opened == uid_validity {
        server.open(folder, mode).await?
    } else {
        server.reopen(folder, mode).await?
    };
    Ok(open)
}
