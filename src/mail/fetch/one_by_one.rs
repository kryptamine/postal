use crate::{domain::uid::Uid, mail::imap, mail::sync::Error};

/// `fetch` of `uids`, none asked for when empty; when the server refuses the
/// batch, each is asked again alone, so one Message it cannot serve does not
/// take the rest with it. A spent download quota is not one Message's
/// fault, so it is returned rather than asked again.
pub async fn fetch<T>(
    uids: &[Uid],
    what: &str,
    mut fetch: impl AsyncFnMut(&[Uid]) -> Result<Vec<T>, imap::Error>,
) -> Result<Vec<T>, Error> {
    if uids.is_empty() {
        return Ok(Vec::new());
    }

    match fetch(uids).await {
        Err(error) if refused(&error) && uids.len() > 1 => {
            let mut fetched = Vec::new();
            for &uid in uids {
                match fetch(&[uid]).await {
                    Ok(one) => fetched.extend(one),
                    Err(error) if refused(&error) => {
                        tracing::warn!("fetching the {what} of {uid} was refused: {error}");
                    }
                    Err(error) => return Err(error.into()),
                }
            }

            Ok(fetched)
        }
        Err(error) if refused(&error) => {
            tracing::warn!("fetching the {what} of {uids:?} was refused: {error}");
            Ok(Vec::new())
        }
        result => Ok(result?),
    }
}

fn refused(error: &imap::Error) -> bool {
    error.refusal().is_some() && !error.over_quota()
}
