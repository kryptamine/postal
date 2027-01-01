//! The row a Message has in the Folder of a Label: kept in `moved` while the
//! Label is off, for an Undo or a refusal to put back.

use rusqlite::{Connection, OptionalExtension, params};

use super::{
    folder_key::FolderKey,
    moves::{drop_row, lose, restore},
    schema::MOVED_ROW,
};
use crate::domain::{body_key::BodyKey, uid::Uid};

/// The rows of Message `?3` kept for the Folder `?2` of Account `?1`.
const KEPT: &str = "by_label AND account = ?1 AND mailbox = ?2 AND body_key = ?3";

/// Takes the Message's row out of the Label's Folder; false, with nothing
/// done, while a move is bringing it back there.
pub(super) fn take(
    connection: &Connection,
    label: FolderKey<'_>,
    message: BodyKey,
) -> rusqlite::Result<bool> {
    let FolderKey { account, folder } = label;
    let uid: Option<Uid> = connection
        .prepare_cached(
            "SELECT uid FROM message INDEXED BY message_by_body
             WHERE account = ?1 AND mailbox = ?2 AND body_key = ?3",
        )?
        .query_row(params![account, folder, message], |row| row.get(0))
        .optional()?;
    let Some(uid) = uid else {
        return Ok(true);
    };

    let back: Option<(i64, bool)> = connection
        .prepare_cached(
            "SELECT id, at_away AND NOT by_label FROM moved
             WHERE account = ?1 AND mailbox = ?2 AND uid = ?3 AND NOT want_away",
        )?
        .query_row(params![account, folder, uid], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    // One kept from before is spent: the Label has been put back on since.
    connection
        .prepare_cached(&format!("DELETE FROM moved WHERE {KEPT} AND want_away"))?
        .execute(params![account, folder, message])?;
    match back {
        Some((_, true)) => return Ok(false),
        Some((id, false)) => connection
            .prepare_cached(
                "UPDATE moved SET want_away = 1, by_label = 1, batch = 0, to_role = NULL,
                     to_folder = NULL
                 WHERE id = ?1",
            )?
            .execute([id])?,
        // Batch 0 is no move's: an Undo names the Labels instead.
        None => connection
            .prepare_cached(&format!(
                "INSERT INTO moved (batch, want_away, at_away, at_uid, at_uid_validity, by_label,
                                    mailbox, uid, {MOVED_ROW})
                 SELECT 0, 1, 0, uid,
                        (SELECT uid_validity FROM mailbox WHERE account = ?1 AND name = ?2), 1,
                        mailbox, uid, {MOVED_ROW} FROM message
                 WHERE account = ?1 AND mailbox = ?2 AND uid = ?3"
            ))?
            .execute(params![account, folder, uid])?,
    };

    drop_row(connection, label, uid)?;
    Ok(true)
}

pub(super) fn put_back(
    connection: &Connection,
    label: FolderKey<'_>,
    message: BodyKey,
) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = label;
    for (id, ..) in kept(connection, label, message)? {
        restore(connection, id)?;
    }

    connection
        .prepare_cached(&format!("UPDATE moved SET want_away = 0 WHERE {KEPT}"))?
        .execute(params![account, folder, message])
        .map(drop)
}

/// The server put the Label on, or took it off. Put back on, the Message has
/// another UID there, so its row stays an Undo's until `settle`.
pub(super) fn sent(
    connection: &Connection,
    label: FolderKey<'_>,
    message: BodyKey,
    added: bool,
) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = label;
    let sql = if added {
        format!("DELETE FROM moved WHERE {KEPT} AND NOT want_away AND NOT at_away")
    } else {
        format!("UPDATE moved SET at_away = 1 WHERE {KEPT}")
    };

    connection
        .prepare_cached(&sql)?
        .execute(params![account, folder, message])
        .map(drop)
}

/// The server refused the change: the row goes back to where the server has
/// the Message, or out of where it has not.
pub(super) fn refused(
    connection: &Connection,
    label: FolderKey<'_>,
    message: BodyKey,
) -> rusqlite::Result<()> {
    for (id, want_away, at_away) in kept(connection, label, message)? {
        if at_away {
            lose(connection, id)?;
            continue;
        }

        if want_away {
            restore(connection, id)?;
        }

        connection
            .prepare_cached("DELETE FROM moved WHERE id = ?1")?
            .execute([id])?;
    }

    Ok(())
}

/// Once the Message is in the Label's Folder under its new UID, the row an
/// Undo put back gives way to it.
pub(super) fn settle(connection: &Connection, label: FolderKey<'_>) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = label;
    let arrived = "by_label AND account = ?1 AND mailbox = ?2 AND NOT want_away AND at_away
        AND EXISTS (SELECT 1 FROM message n INDEXED BY message_by_body
                    WHERE n.account = ?1 AND n.mailbox = ?2 AND n.body_key = moved.body_key
                      AND n.uid != moved.uid)";
    connection
        .prepare_cached(&format!(
            "DELETE FROM message WHERE account = ?1 AND mailbox = ?2
               AND uid IN (SELECT uid FROM moved WHERE {arrived})"
        ))?
        .execute(params![account, folder])?;
    connection
        .prepare_cached(&format!("DELETE FROM moved WHERE {arrived}"))?
        .execute(params![account, folder])
        .map(drop)
}

fn kept(
    connection: &Connection,
    label: FolderKey<'_>,
    message: BodyKey,
) -> rusqlite::Result<Vec<(i64, bool, bool)>> {
    let FolderKey { account, folder } = label;
    connection
        .prepare_cached(&format!(
            "SELECT id, want_away, at_away FROM moved WHERE {KEPT}"
        ))?
        .query_map(params![account, folder, message], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect()
}
