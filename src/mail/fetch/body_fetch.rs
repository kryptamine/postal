use crate::{
    cache::{Cache, Written},
    domain::folder_name::FolderName,
    domain::message_ref::MessageRef,
    domain::uid::Uid,
    mail::cached_uids::Unreached,
    mail::fetch::attachment_fetch::AttachmentRequest,
    mail::fetch::inline_fetch::InlineRequest,
    mail::fetch::part_fetch,
    mail::imap::OpenFolder,
    mail::sync::Error,
    mail::update::Update,
};

/// Work for the fetch connection, as its channel carries it.
pub enum Request {
    Standing(Standing),
    OneShot(OneShot),
}

/// Work kept across reconnects until served. Each replaces the one of its
/// kind before it.
pub enum Standing {
    Bodies(BodyRequest),
    /// The page of Messages of this Folder older than every cached one.
    Backfill(FolderName),
    /// What a Reply or a Forward waits on: served first, and never passed
    /// over for a later request.
    Awaited(AwaitedRequest),
}

/// Work served once, in turn. When its connection drops, it is answered
/// with an offline failure.
pub enum OneShot {
    Attachment(AttachmentRequest),
    /// The inline images of a Message opened in the browser.
    Inline(InlineRequest),
}

pub struct AwaitedRequest {
    pub bodies: Vec<MessageRef>,
    pub attachments: Vec<AttachmentRequest>,
}

/// Bodies the Preview needs, by UID in `folder`. Each request replaces the
/// one before it, so it names every body still missing. The selected one
/// comes alone, so it does not wait on its neighbours.
pub struct BodyRequest {
    pub folder: FolderName,
    pub selected: Option<Uid>,
    pub neighbours: Vec<Uid>,
}

/// How one fetch of bodies ended.
pub enum Fetched {
    /// These UIDs' bodies are now in the Cache.
    Stored(Vec<Uid>),
    /// The server answered `NO` for these UIDs, with this reason.
    Refused { uids: Vec<Uid>, reason: String },
}

impl Fetched {
    fn uids(&self) -> &[Uid] {
        match self {
            Self::Stored(uids) | Self::Refused { uids, .. } => uids,
        }
    }
}

/// Fetches `uids` and says how it went. A `NO` names no UID: they are asked
/// again one by one, so a single refused body does not take its batch with it.
/// A UID the server answers nothing for is refused as no longer held, and its
/// row dropped.
pub async fn fetch_each(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    uids: &[Uid],
    send: &impl Fn(Update),
) -> Result<(), Error> {
    let mut unanswered = uids.to_vec();
    let mut tell = |fetched: Fetched| {
        unanswered.retain(|uid| !fetched.uids().contains(uid));
        send(Update::Bodies(folder.clone(), fetched));
    };

    match fetch(open, cache, folder, uids.to_vec()).await? {
        Fetched::Refused { uids, .. } if uids.len() > 1 => {
            for uid in uids {
                tell(fetch(open, cache, folder, vec![uid]).await?);
            }
        }
        done => tell(done),
    }

    if !unanswered.is_empty() {
        let refused = Fetched::Refused {
            uids: unanswered.clone(),
            reason: part_fetch::NOT_HELD.to_owned(),
        };

        send(Update::Bodies(folder.clone(), refused));
        if drop_gone(open, cache, folder, unanswered).await? == Written::Done {
            send(Update::Inbox);
        }
    }

    Ok(())
}

/// Asked by `SEARCH` first: a server may leave a Message it still has out of
/// a `FETCH`, and the next resync would bring its row back.
async fn drop_gone(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    mut uids: Vec<Uid>,
) -> Result<Written, Error> {
    let (Some(&first), Some(&last)) = (uids.iter().min(), uids.iter().max()) else {
        return Ok(Written::Done);
    };

    let held = open.uids(first, last).await?;
    uids.retain(|uid| !held.contains(uid));
    tracing::info!("{folder} no longer has {uids:?}: dropping their rows");
    Ok(cache.drop_gone(folder, open.state.uid_validity, &uids)?)
}

async fn fetch(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    uids: Vec<Uid>,
) -> Result<Fetched, Error> {
    let bodies = match open.bodies(&uids).await {
        Ok(bodies) => bodies,
        Err(error) => {
            let Some(reason) = error.refusal() else {
                return Err(error.into());
            };

            tracing::warn!("fetching the bodies of {uids:?} was refused: {error}");
            let reason = reason.to_owned();
            return Ok(Fetched::Refused { uids, reason });
        }
    };

    if cache.write_bodies(folder, open.state.uid_validity, &bodies)? == Written::Renumbered {
        let reason = Unreached::Renumbered.reason().to_owned();
        return Ok(Fetched::Refused { uids, reason });
    }

    tracing::debug!("fetched {} of {} bodies", bodies.len(), uids.len());
    Ok(Fetched::Stored(
        bodies.into_iter().map(|(uid, _)| uid).collect(),
    ))
}
