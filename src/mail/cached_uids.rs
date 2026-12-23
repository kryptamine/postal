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
    let next = server
        .opened(folder, Mode::Examine)
        .and_then(|state| state.uid_next);
    let told = uids.iter().all(|&uid| next.is_some_and(|next| uid < next));
    let opened = open(server, cache, folder, Mode::Examine, told).await?;
    if matches!(opened, Err(Unreached::Renumbered)) && !renumbered.contains(folder) {
        renumbered.push(folder.clone());
    }

    Ok(opened)
}

/// Selects `folder` to change Messages queued under `uid_validity`: the
/// other connection may have refetched it since. IDLE told this one of those
/// past the open's UIDNEXT, so they open nothing anew.
pub async fn select<'a>(
    server: &'a mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    uid_validity: Option<u32>,
) -> Result<Result<OpenFolder<'a>, Unreached>, Error> {
    let opened = open(server, cache, folder, Mode::Select, true).await?;
    Ok(opened.and_then(|open| {
        if uid_validity.is_none_or(|queued| open.uids_hold(queued)) {
            Ok(open)
        } else {
            Err(Unreached::Renumbered)
        }
    }))
}

async fn open<'a>(
    server: &'a mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
    mode: Mode,
    told: bool,
) -> Result<Result<OpenFolder<'a>, Unreached>, Error> {
    let known = |cache: &Cache| -> Result<Option<u32>, Error> {
        Ok(cache.state(folder)?.map(|state| state.uid_validity))
    };

    // The Cache may be the newer one: the other connection refetches too.
    let opened = server.opened(folder, mode).map(|state| state.uid_validity);
    let open = if told && opened == known(cache)? {
        server.open(folder, mode).await?
    } else {
        server.reopen(folder, mode).await?
    };
    let Some(open) = open else {
        return Ok(Err(Unreached::Gone));
    };

    if known(cache)?.is_some_and(|known| !open.uids_hold(known)) {
        tracing::warn!("{folder} has a new UIDVALIDITY");
        return Ok(Err(Unreached::Renumbered));
    }

    Ok(Ok(open))
}
