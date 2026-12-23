use std::collections::{BTreeMap, HashMap};

use crate::{
    cache::{Cache, Written},
    domain::folder_name::FolderName,
    domain::text_part::TextPart,
    domain::uid::Uid,
    mail::fetch::one_by_one,
    mail::imap::OpenFolder,
    mail::passes::snippet,
    mail::sync::Error,
};

/// Messages per batch: each batch is one Cache write and one redraw.
const BATCH: usize = 50;

/// The second fetch phase: cuts a Snippet, empty when the server sends none,
/// for every Message of the open `folder` still without one, newest first;
/// with `below`, only lower UIDs. `written` follows each batch.
pub async fn fetch(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    below: Option<Uid>,
    written: impl Fn(),
) -> Result<(), Error> {
    while batch(open, cache, folder, below, &written).await? {}
    Ok(())
}

/// One batch of what `fetch` cuts; `false` when none was left to
/// cut, or `folder` was refetched under a new UIDVALIDITY meanwhile.
pub async fn batch(
    open: &mut OpenFolder<'_>,
    cache: &Cache,
    folder: &FolderName,
    below: Option<Uid>,
    written: impl Fn(),
) -> Result<bool, Error> {
    let pending = cache.pending_snippets(folder, BATCH, below)?;
    if pending.is_empty() {
        return Ok(false);
    }

    let snippets = cut(open, &pending).await?;
    if cache.write_snippets(folder, open.state.uid_validity, &snippets)? == Written::Renumbered {
        return Ok(false);
    }

    tracing::info!("cut {} Snippets", snippets.len());
    written();
    Ok(true)
}

/// The Snippet of each `(uid, part)` of the open Folder, empty when the
/// server sends none.
pub async fn cut(
    open: &mut OpenFolder<'_>,
    pending: &[(Uid, TextPart)],
) -> Result<Vec<(Uid, String)>, Error> {
    let asked: Vec<_> = pending.iter().map(|(uid, part)| (*uid, part)).collect();
    let raw = parts(open, &asked, snippet::FETCHED).await?;
    Ok(pending
        .iter()
        .map(|(uid, part)| {
            let snippet = raw
                .get(uid)
                .map(|bytes| snippet::from_part(bytes, part))
                .unwrap_or_default();
            (*uid, snippet)
        })
        .collect())
}

/// The first `octets` of each `(uid, part)` of the open Folder, as sent;
/// a UID the server did not answer for is left out.
pub async fn parts(
    open: &mut OpenFolder<'_>,
    pending: &[(Uid, &TextPart)],
    octets: u32,
) -> Result<HashMap<Uid, Vec<u8>>, Error> {
    // One FETCH asks for one section, so the batch splits by section.
    let mut by_section: BTreeMap<&str, Vec<Uid>> = BTreeMap::new();
    for (uid, part) in pending {
        by_section.entry(&part.section).or_default().push(*uid);
    }

    let mut raw = HashMap::new();
    for (section, uids) in by_section {
        let text = async |uids: &[Uid]| open.text_parts(uids, section, octets).await;
        raw.extend(one_by_one::fetch(&uids, "text part", text).await?);
    }

    Ok(raw)
}
