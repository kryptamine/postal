use rusqlite::{Connection, params};

use super::{Cache, Error, folder_key::FolderKey, state};
use crate::{domain::folder_name::FolderName, domain::new_message::NewMessage, domain::uid::Uid};

/// What a page below a Folder's cached rows is fetched against: its oldest
/// cached UID, and the UIDVALIDITY that UID was read under.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub oldest: Uid,
    pub uid_validity: u32,
}

impl Cache {
    /// `None` before the first resync of `folder`, or while it has no row.
    pub fn edge(&self, folder: &FolderName) -> Result<Option<Edge>, Error> {
        Ok(edge(&self.connection(), self.key(folder))?)
    }

    /// Adds `older` below `edge`, leaving the Folder's state as the last
    /// resync wrote it. False, with nothing written, when the edge moved
    /// since: the check and the write are one transaction.
    pub fn add_below(
        &self,
        folder: &FolderName,
        edge: Edge,
        older: &[NewMessage],
    ) -> Result<bool, Error> {
        let key = self.key(folder);
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            if self::edge(&transaction, key)? != Some(edge) {
                return Ok(false);
            }

            state::insert(&transaction, key, older)?;
            transaction.commit()?;
            Ok(true)
        })
    }
}

fn edge(connection: &Connection, key: FolderKey<'_>) -> rusqlite::Result<Option<Edge>> {
    let FolderKey { account, folder } = key;
    let (oldest, uid_validity): (Option<Uid>, Option<u32>) = connection
        .prepare_cached(
            "SELECT (SELECT min(uid) FROM message WHERE account = ?2 AND mailbox = ?1
                       AND NOT EXISTS (SELECT 1 FROM undone u WHERE u.account = ?2
                             AND u.mailbox = ?1 AND u.uid = message.uid
                             AND (u.at_away OR u.at_uid != u.uid))),
                    (SELECT uid_validity FROM mailbox WHERE account = ?2 AND name = ?1)",
        )?
        .query_row(params![folder, account], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    Ok(oldest.zip(uid_validity).map(|(oldest, uid_validity)| Edge {
        oldest,
        uid_validity,
    }))
}
