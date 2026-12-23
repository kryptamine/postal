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
/// so such a UID opens `folder` anew.
pub async fn examine<'a>(
    server: &'a mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    uids: &[Uid],
) -> Result<Result<OpenFolder<'a>, Unreached>, Error> {
    let known = cache.state(folder)?.map(|state| state.uid_validity);
    let next = server
        .opened(folder, Mode::Examine)
        .and_then(|state| state.uid_next);
    let told = uids.iter().all(|&uid| next.is_some_and(|next| uid < next));
    let covered = told && known.is_some_and(|known| holds(server, folder, Mode::Examine, known));
    let Some(open) = open(server, folder, Mode::Examine, covered).await? else {
        return Ok(Err(Unreached::Gone));
    };

    // The other connection may have refetched it since `known` was read.
    if cache.renumbered(folder, open.state.uid_validity)? {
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
    let Some(queued) = uid_validity else {
        return Ok(Err(Unreached::Renumbered));
    };

    let covered = holds(server, folder, Mode::Select, queued);
    let Some(open) = open(server, folder, Mode::Select, covered).await? else {
        return Ok(Err(Unreached::Gone));
    };

    if open.uids_hold(queued) {
        Ok(Ok(open))
    } else {
        Ok(Err(Unreached::Renumbered))
    }
}

/// Whether `folder` is open already under `uid_validity`: what another
/// connection cached may be newer than this one's open.
fn holds(server: &ImapSession, folder: &FolderName, mode: Mode, uid_validity: u32) -> bool {
    let open = server.opened(folder, mode);
    open.is_some_and(|state| state.uid_validity == uid_validity)
}

async fn open<'a>(
    server: &'a mut ImapSession,
    folder: &FolderName,
    mode: Mode,
    covered: bool,
) -> Result<Option<OpenFolder<'a>>, Error> {
    Ok(if covered {
        server.open(folder, mode).await?
    } else {
        server.reopen(folder, mode).await?
    })
}
