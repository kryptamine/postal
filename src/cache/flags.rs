use rusqlite::{Connection, OptionalExtension, params};

use super::{Cache, Error, folder_key::FolderKey};
use crate::{
    domain::body_key::BodyKey, domain::flag::Flag, domain::flag_change::FlagChange,
    domain::folder_name::FolderName, domain::message_ref::MessageRef, domain::uid::Uid,
};

/// A Folder's flag changes for the server.
pub struct FolderFlags {
    pub folder: FolderName,
    /// What the UIDs hold under; `None` when the Cache cannot tell.
    pub uid_validity: Option<u32>,
    pub changes: Vec<FlagChange>,
}

impl Cache {
    /// Sets `flag`, or takes it off, on each `(folder, uid)` and on Gmail's
    /// copies of it in other Folders, and queues the change for the server.
    /// Returns whether any row changed.
    pub fn set_flag(
        &self,
        messages: &[MessageRef],
        flag: Flag,
        added: bool,
    ) -> Result<bool, Error> {
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let mut changed = false;
            for MessageRef { folder, uid } in messages {
                changed |= set(&transaction, self.key(folder), *uid, (flag, added))?;
            }

            transaction.commit()?;
            Ok(changed)
        })
    }

    /// Sets `\Answered` on `uid` of `folder`, as `set_flag` does, and queues
    /// it for the server though the Message is not cached.
    pub fn answer(&self, folder: &FolderName, uid: Uid) -> Result<(), Error> {
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let (key, answered) = (self.key(folder), (Flag::Answered, true));
            set(&transaction, key, uid, answered)?;
            queue(&transaction, key, uid, answered)?;
            transaction.commit()
        })
    }

    /// The flag changes the server has not acknowledged, by Folder.
    pub fn pending_flags(&self) -> Result<Vec<FolderFlags>, Error> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT mailbox, uid, flag, added,
                    (SELECT uid_validity FROM mailbox b
                     WHERE b.account = f.account AND b.name = f.mailbox)
             FROM flag_change f WHERE account = ?1 ORDER BY mailbox, uid, flag",
        )?;
        let mut pending: Vec<FolderFlags> = Vec::new();
        for row in statement.query_map([self.email()], |row| {
            Ok((
                row.get::<_, FolderName>(0)?,
                row.get(1)?,
                row.get::<_, String>(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })? {
            let (folder, uid, flag, added, uid_validity) = row?;
            let Some(flag) = Flag::from_name(&flag) else {
                continue;
            };

            let change = FlagChange { uid, flag, added };
            match pending.last_mut() {
                Some(last) if last.folder == folder => last.changes.push(change),
                _ => pending.push(FolderFlags {
                    folder,
                    uid_validity,
                    changes: vec![change],
                }),
            }
        }

        Ok(pending)
    }

    /// Drops `changes` of `folder` from the queue; one changed again since
    /// stays queued.
    pub fn flags_sent(&self, folder: &FolderName, changes: &[FlagChange]) -> Result<(), Error> {
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let mut delete = transaction.prepare_cached(
                "DELETE FROM flag_change WHERE account = ?5 AND mailbox = ?1 AND uid = ?2
                   AND flag = ?3 AND added = ?4",
            )?;
            for change in changes {
                delete.execute(params![
                    folder,
                    change.uid,
                    change.flag.name(),
                    change.added,
                    self.email()
                ])?;
            }

            drop(delete);
            transaction.commit()
        })
    }
}

/// The column that keeps `flag`, and what it holds with the flag set or not.
pub(super) const fn stored(flag: Flag, set: bool) -> (&'static str, bool) {
    match flag {
        Flag::Seen => ("unread", !set),
        Flag::Answered => ("answered", set),
        Flag::Starred => ("starred", set),
    }
}

/// One Message of `Cache::set_flag`; false when it is not cached or already so.
fn set(
    connection: &Connection,
    key: FolderKey<'_>,
    uid: Uid,
    (flag, added): (Flag, bool),
) -> rusqlite::Result<bool> {
    let FolderKey { account, folder } = key;
    let (column, value) = stored(flag, added);
    let body: Option<BodyKey> = connection
        .prepare_cached(&format!(
            "SELECT body_key FROM message WHERE account = ?1 AND mailbox = ?2 AND uid = ?3
               AND {column} != ?4"
        ))?
        .query_row(params![account, folder, uid, value], |row| row.get(0))
        .optional()?;
    let Some(body) = body else {
        return Ok(false);
    };

    // Only Gmail's body key names one Message in every Folder, and its
    // flags are shared by them all.
    let changing = format!(
        "account = ?1 AND ((mailbox = ?2 AND uid = ?3) OR (body_key = ?5 AND thread IS NOT NULL))
           AND {column} != ?4"
    );
    let row = params![account, folder, uid, value, body];
    if flag == Flag::Seen {
        connection
            .prepare_cached(&format!(
                "UPDATE mailbox SET unread = max(unread + iif(?4, 1, -1), 0) WHERE account = ?1
                   AND name IN (SELECT mailbox FROM message WHERE {changing})"
            ))?
            .execute(row)?;
    }

    connection
        .prepare_cached(&format!(
            "UPDATE message SET {column} = ?4 WHERE {changing}"
        ))?
        .execute(row)?;
    connection
        .prepare_cached(&format!(
            "UPDATE thread_message SET {column} = ?3 WHERE account = ?1 AND key = ?2"
        ))?
        .execute(params![account, body, value])?;
    queue(connection, key, uid, (flag, added))?;
    Ok(true)
}

/// Queues `flag` on `uid` of `folder` for the server, under the UID the
/// server holds it by after an Undo.
fn queue(
    connection: &Connection,
    key: FolderKey<'_>,
    uid: Uid,
    (flag, added): (Flag, bool),
) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = key;
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO flag_change (account, mailbox, uid, flag, added)
             VALUES (?5, ?1, coalesce(
                 (SELECT at_uid FROM undone
                  WHERE account = ?5 AND mailbox = ?1 AND uid = ?2 AND NOT at_away), ?2
             ), ?3, ?4)",
        )?
        .execute(params![folder, uid, flag.name(), added, account])?;
    Ok(())
}
