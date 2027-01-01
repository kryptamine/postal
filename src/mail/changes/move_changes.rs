use crate::{
    cache::{Cache, Destination, Goal, PendingMove},
    domain::folder::Role,
    domain::folder_name::FolderName,
    domain::uid::Uid,
    mail::cached_uids,
    mail::imap::{ImapSession, Moved},
    mail::role_folder,
    mail::sync::{self, Error},
    mail::update::Update,
};

/// The moves sent together: a Label is stored through Gmail's All Mail, so
/// a Message must be back in it by then, and not yet gone from it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Leg {
    /// To Trash or Spam, or off the server.
    OutOfAllMail,
    Within,
}

/// Makes every move of `leg` the Cache queues for the server, selecting the
/// Folder each starts from.
pub async fn send(
    server: &mut ImapSession,
    cache: &Cache,
    leg: Leg,
    send: &impl Fn(Update),
) -> Result<(), Error> {
    let mut pending = cache.pending_moves()?;
    if pending.is_empty() {
        return Ok(());
    }

    let folders = cache.folders()?;
    let last = leg == Leg::OutOfAllMail;
    pending.retain(|m| m.to.outside_all_mail(&folders) == last);
    if pending.is_empty() {
        return Ok(());
    }

    let mut destinations = Destinations {
        copies: Copies::of(server, cache)?,
        found: Vec::new(),
    };
    let mut landed: Vec<FolderName> = Vec::new();
    for group in pending
        .chunk_by(|a, b| (&a.from, a.uid_validity, &a.to) == (&b.from, b.uid_validity, &b.to))
    {
        let to = if group[0].to == Destination::Goal(Goal::Erase) {
            erase(server, cache, group, send).await?;
            None
        } else {
            move_group(server, cache, group, &mut destinations, send).await?
        };

        if let Some(to) = to.filter(|to| !landed.contains(to)) {
            landed.push(to);
        }
    }

    for folder in &landed {
        resync(server, cache, folder).await?;
    }

    send(Update::Inbox);
    Ok(())
}

/// Moves `group`, all from one Folder to one goal, and returns the Folder
/// it landed in; `None` when it stays where it is.
async fn move_group(
    server: &mut ImapSession,
    cache: &Cache,
    group: &[PendingMove],
    destinations: &mut Destinations,
    send: &impl Fn(Update),
) -> Result<Option<FolderName>, Error> {
    let first = &group[0];
    let to = destinations.folder(server, cache, &first.to, send).await?;
    let Some(to) = to else {
        if let Destination::Goal(Goal::Role(role)) = first.to {
            tracing::warn!("no {role:?} Folder: {} moves taken back", group.len());
            send(Update::NoFolder(role));
        }

        refused(cache, group, send)?;
        return Ok(None);
    };

    // The role's Folder may turn out to be the one the Messages are in.
    if to == first.from {
        refused(cache, group, send)?;
        return Ok(None);
    }

    let opened = cached_uids::select(server, &first.from, first.uid_validity);
    let Ok(mut open) = opened.await? else {
        tracing::warn!("{} moves out of {} taken back", group.len(), first.from);
        refused(cache, group, send)?;
        return Ok(None);
    };

    let uids: Vec<Uid> = group.iter().map(|m| m.uid).collect();
    let moved = if destinations.copies.instead(&first.from, &to) {
        open.copy_to(&uids, &to).await
    } else {
        open.move_to(&uids, &to).await
    };

    let moved = match moved {
        Err(error) if error.refusal().is_some() => {
            tracing::warn!("moving out of {} was refused: {error}", first.from);
            refused(cache, group, send)?;
            return Ok(None);
        }
        result => result?,
    };

    if !record(cache, group, &to, &moved)? {
        send(Update::Unrestored);
    }

    Ok(Some(to))
}

/// Erases `group` from the Folder it is in, or leaves it there when the
/// server cannot.
async fn erase(
    server: &mut ImapSession,
    cache: &Cache,
    group: &[PendingMove],
    send: &impl Fn(Update),
) -> Result<(), Error> {
    let from = &group[0].from;
    let opened = cached_uids::select(server, from, group[0].uid_validity);
    let Ok(mut open) = opened.await? else {
        tracing::warn!("{} erases in {from} taken back", group.len());
        return refused(cache, group, send);
    };

    let uids: Vec<Uid> = group.iter().map(|m| m.uid).collect();
    let erased = match open.erase(&uids).await {
        Err(error) if error.refusal().is_some() => {
            tracing::warn!("erasing in {from} was refused: {error}");
            false
        }
        result => result?,
    };

    if !erased {
        send(Update::Unerased);
        return refused(cache, group, send);
    }

    cache.erased(group)?;
    Ok(())
}

/// Brings a cached Folder moved into up to the server, so the Messages
/// show there before it is opened; one never synced waits for its opening.
pub(super) async fn resync(
    server: &mut ImapSession,
    cache: &Cache,
    folder: &FolderName,
) -> Result<(), Error> {
    if cache.state(folder)?.is_none() {
        return Ok(());
    }

    let resynced = sync::resync(
        server,
        cache,
        folder,
        sync::EXAMINED,
        sync::Progress::SILENT,
    );
    resynced.await.map(drop)
}

/// On Gmail a move out of All Mail but to Trash or Spam is a copy:
/// docs/adr/0026-move-and-archive.md.
struct Copies {
    all_mail: Option<FolderName>,
    apart: Vec<FolderName>,
}

impl Copies {
    fn of(server: &ImapSession, cache: &Cache) -> Result<Self, Error> {
        let folders = if server.gmail() {
            cache.folders()?
        } else {
            Vec::new()
        };

        let all_mail = folders.iter().find(|f| f.role == Some(Role::All));
        Ok(Self {
            all_mail: all_mail.map(|f| f.name.clone()),
            apart: folders
                .iter()
                .filter(|f| f.role.is_some_and(Role::outside_all_mail))
                .map(|f| f.name.clone())
                .collect(),
        })
    }

    fn instead(&self, from: &FolderName, to: &FolderName) -> bool {
        self.all_mail.as_ref() == Some(from) && !self.apart.contains(to)
    }
}

/// What one pass knows of where its moves go.
struct Destinations {
    copies: Copies,
    /// Each role's Folder, looked up once.
    found: Vec<(Role, Option<FolderName>)>,
}

impl Destinations {
    async fn folder(
        &mut self,
        server: &mut ImapSession,
        cache: &Cache,
        to: &Destination,
        send: &impl Fn(Update),
    ) -> Result<Option<FolderName>, Error> {
        let role = match to {
            Destination::Back(folder) | Destination::Goal(Goal::Folder(folder)) => {
                return Ok(Some(folder.clone()));
            }
            Destination::Goal(Goal::Role(role)) => *role,
            // Never asked: an erase has no Folder to go to.
            Destination::Goal(Goal::Erase) => return Ok(None),
        };

        if let Some((_, folder)) = self.found.iter().find(|(r, _)| *r == role) {
            return Ok(folder.clone());
        }

        let folder = with_role(server, cache, role, send).await?;
        self.found.push((role, folder.clone()));
        Ok(folder)
    }
}

/// The Folder with `role`; for Archive on Gmail, All Mail, as archiving
/// there takes the Inbox label off.
async fn with_role(
    server: &mut ImapSession,
    cache: &Cache,
    role: Role,
    send: &impl Fn(Update),
) -> Result<Option<FolderName>, Error> {
    let found = role_folder::find(server, cache, role, send).await?;
    if found.is_none() && role == Role::Archive && server.gmail() {
        return role_folder::find(server, cache, Role::All, send).await;
    }

    Ok(found)
}

/// Writes where the server put `group`, into `to` under the UIDs `moved`
/// names; false when an Undo's Message is out of reach.
fn record(
    cache: &Cache,
    group: &[PendingMove],
    to: &FolderName,
    moved: &[Moved],
) -> Result<bool, Error> {
    // A server with UIDPLUS names each Message it moved.
    let there = |uid| {
        moved
            .iter()
            .find(|moved| moved.from == uid)
            .map(|moved| (moved.to, moved.uid_validity))
    };
    let mut reached = true;
    for m in group {
        reached &= cache.arrived(m, to, there(m.uid))?;
    }

    Ok(reached)
}

/// Leaves every Message of `group` where the server has it.
fn refused(cache: &Cache, group: &[PendingMove], send: &impl Fn(Update)) -> Result<(), Error> {
    let mut reached = true;
    for m in group {
        reached &= cache.refused(m)?;
    }

    if !reached {
        send(Update::Unrestored);
    }

    Ok(())
}
