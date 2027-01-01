use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    Cache, Changes, Error, Reported, Written, correspondence, flags, folder_key::FolderKey, moves,
    told_labels,
};
use crate::{
    domain::flag::Flag, domain::folder_name::FolderName, domain::new_message::NewMessage,
    domain::sync_state::SyncState, domain::uid::Uid,
};

impl Cache {
    /// `None` before the first resync of `folder`.
    pub fn state(&self, folder: &FolderName) -> Result<Option<SyncState>, Error> {
        let state = self
            .connection()
            .prepare_cached(
                "SELECT uid_validity, uid_next, highest_modseq FROM mailbox
                 WHERE account = ?2 AND name = ?1 AND uid_validity IS NOT NULL",
            )?
            .query_row(params![folder, self.email()], |row| {
                Ok(SyncState {
                    uid_validity: row.get(0)?,
                    uid_next: row.get(1)?,
                    highest_modseq: row.get(2)?,
                })
            })
            .optional()?;
        Ok(state)
    }

    /// Every UID of `folder` the server holds as the Cache knows it,
    /// ascending: a queued move's too, an Undo's old one not.
    pub fn uids(&self, folder: &FolderName) -> Result<Vec<Uid>, Error> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT uid FROM message WHERE account = ?2 AND mailbox = ?1
               AND NOT EXISTS (SELECT 1 FROM undone u
                 WHERE u.account = ?2 AND u.mailbox = ?1 AND u.uid = message.uid
                   AND (u.at_away OR u.at_uid != u.uid))
             UNION SELECT uid FROM leaving WHERE account = ?2 AND mailbox = ?1
             ORDER BY uid",
        )?;
        let uids = statement
            .query_map(params![folder, self.email()], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        Ok(uids)
    }

    /// Whether the Cache, holding `cached` Messages of `folder`, held every
    /// one when the server last counted them: then the server has nothing
    /// older than the Cache.
    pub fn whole(&self, folder: &FolderName, cached: usize) -> Result<bool, Error> {
        let exists = self.exists(folder)?;
        Ok(exists.is_some_and(|exists| usize::try_from(exists).is_ok_and(|n| cached >= n)))
    }

    /// The server's Message count of `folder` as last written; `None`
    /// before its first resync.
    pub fn exists(&self, folder: &FolderName) -> Result<Option<u32>, Error> {
        let exists = self
            .connection()
            .prepare_cached("SELECT exists_count FROM mailbox WHERE account = ?2 AND name = ?1")?
            .query_row(params![folder, self.email()], |row| row.get(0))
            .optional()?
            .flatten();
        Ok(exists)
    }

    pub fn oldest_uid(&self, folder: &FolderName) -> Result<Option<Uid>, Error> {
        let oldest = self
            .connection()
            .prepare_cached("SELECT min(uid) FROM message WHERE account = ?2 AND mailbox = ?1")?
            .query_row(params![folder, self.email()], |row| row.get(0))?;
        Ok(oldest)
    }

    pub fn oldest_arrival(&self, folder: &FolderName) -> Result<Option<DateTime<Utc>>, Error> {
        let oldest: Option<i64> = self
            .connection()
            .prepare_cached(
                "SELECT min(received) FROM message WHERE account = ?2 AND mailbox = ?1",
            )?
            .query_row(params![folder, self.email()], |row| row.get(0))?;
        Ok(oldest.and_then(|at| DateTime::from_timestamp(at, 0)))
    }

    /// Whether `folder` is cached under another UIDVALIDITY than this one,
    /// which the server gave it when last opened; false before its first resync.
    pub fn renumbered(&self, folder: &FolderName, uid_validity: u32) -> Result<bool, Error> {
        let known = self.state(folder)?;
        Ok(known.is_some_and(|known| known.uid_validity != uid_validity))
    }

    /// Writes `changes` over the cached rows of `folder`.
    pub fn apply(&self, folder: &FolderName, changes: &Changes) -> Result<Written, Error> {
        let uid_validity = changes.reported.state.uid_validity;
        self.write_under(folder, uid_validity, |transaction| {
            apply(transaction, self.key(folder), changes)
        })
    }

    /// Drops the rows of `uids`, gone from the server's `folder`. The counts
    /// it last reported stay.
    pub fn drop_gone(
        &self,
        folder: &FolderName,
        uid_validity: u32,
        uids: &[Uid],
    ) -> Result<Written, Error> {
        self.write_under(folder, uid_validity, |transaction| {
            expunge(transaction, self.key(folder), uids)
        })
    }

    /// Writes `newest` and what the server `reported` in place of every
    /// cached row of `folder`, noting a new UIDVALIDITY for `take_refetched`.
    pub fn replace(
        &self,
        folder: &FolderName,
        reported: &Reported,
        newest: &[NewMessage],
    ) -> Result<(), Error> {
        let key = self.key(folder);
        let uid_validity = reported.state.uid_validity;
        let renumbered = self.renumbered(folder, uid_validity)?;
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            uproot(&transaction, key, uid_validity)?;
            // With none to take their place, what an Undo put back stays.
            let kept = if newest.is_empty() {
                "NOT EXISTS (SELECT 1 FROM undone u WHERE u.account = ?2 AND u.mailbox = ?1
                               AND u.uid = message.uid)"
            } else {
                "TRUE"
            };

            transaction.execute(
                &format!("DELETE FROM message WHERE account = ?2 AND mailbox = ?1 AND {kept}"),
                params![folder, key.account],
            )?;
            insert(&transaction, key, newest)?;
            moves::settle(&transaction, key)?;
            write_state(&transaction, key, reported)?;
            transaction.commit()
        })?;
        if renumbered {
            self.note_refetched(folder);
        }

        Ok(())
    }
}

/// Drops the changes queued for the rows of a Folder now under
/// `uid_validity`, and the moves it strands.
fn uproot(connection: &Connection, key: FolderKey<'_>, uid_validity: u32) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = key;
    connection.execute(
        "DELETE FROM flag_change WHERE account = ?2 AND mailbox = ?1",
        params![folder, account],
    )?;

    // Moves outlive a refetch while UIDVALIDITY holds: their UIDs still
    // name the same Messages, and an Undo still needs them.
    let held: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM mailbox WHERE account = ?2 AND name = ?1
                          AND uid_validity = ?3)",
        params![folder, account, uid_validity],
        |row| row.get(0),
    )?;
    if !held {
        moves::uproot(connection, key)?;
    }

    moves::unname(connection, key, uid_validity)
}

fn apply(connection: &Connection, key: FolderKey<'_>, changes: &Changes) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = key;
    insert(connection, key, &changes.new)?;
    insert(connection, key, &changes.missed)?;
    moves::settle(connection, key)?;
    expunge(connection, key, &changes.expunged)?;

    // The server's flag is older than a change still queued for it.
    for flag in Flag::ALL {
        let (column, _) = flags::stored(flag, true);
        let mut update = connection.prepare_cached(&format!(
            "UPDATE message SET {column} = ?3 WHERE account = ?5 AND mailbox = ?1 AND uid = ?2
               AND NOT EXISTS (SELECT 1 FROM flag_change WHERE account = ?5 AND mailbox = ?1
                                 AND uid = ?2 AND flag = ?4)"
        ))?;
        for (uid, told) in &changes.flags {
            let (_, value) = flags::stored(flag, told.has(flag));
            update.execute(params![folder, uid, value, flag.name(), account])?;
        }
    }

    write_state(connection, key, &changes.reported)
}

/// A row an Undo put back stays: the expunge is its move's.
fn expunge(connection: &Connection, key: FolderKey<'_>, uids: &[Uid]) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = key;
    let mut delete = connection.prepare_cached(
        "DELETE FROM message WHERE account = ?3 AND mailbox = ?1 AND uid = ?2
           AND NOT EXISTS (SELECT 1 FROM undone WHERE account = ?3 AND mailbox = ?1 AND uid = ?2)",
    )?;
    for uid in uids {
        delete.execute(params![folder, uid, account])?;
    }

    Ok(())
}

fn write_state(
    connection: &Connection,
    key: FolderKey<'_>,
    reported: &Reported,
) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = key;
    let state = &reported.state;
    connection.execute(
        "INSERT INTO mailbox
             (account, name, uid_validity, uid_next, highest_modseq, unread, exists_count,
              messages)
         VALUES (?6, ?1, ?2, ?3, ?4, ?5, ?7, ?7)
         ON CONFLICT (account, name) DO UPDATE SET uid_validity = excluded.uid_validity,
             uid_next = excluded.uid_next, highest_modseq = excluded.highest_modseq,
             unread = excluded.unread, exists_count = excluded.exists_count,
             messages = excluded.messages",
        params![
            folder,
            state.uid_validity,
            state.uid_next,
            state.highest_modseq,
            reported.unread,
            account,
            reported.exists,
        ],
    )?;
    Ok(())
}

/// A row whose move the server has yet to see stays out, and one whose Label
/// it has yet to take off: the server still lists it in `folder`.
pub(super) fn insert(
    connection: &Connection,
    key: FolderKey<'_>,
    rows: &[NewMessage],
) -> rusqlite::Result<()> {
    let FolderKey { account, folder } = key;
    let mut insert = connection.prepare_cached(
        "INSERT OR REPLACE INTO message
         (uid, body_key, received, received_offset, unread, sender, subject, snippet,
          text_section, text_encoding, text_charset, text_html, mailbox, thread, from_me,
          answered, account, from_line, to_line, attachments, root, starred)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                ?18, ?19, ?20, ?21, ?22
         WHERE NOT EXISTS (SELECT 1 FROM leaving WHERE account = ?17 AND mailbox = ?13
                             AND uid = ?1)
           AND NOT EXISTS (SELECT 1 FROM label_change WHERE account = ?17 AND key = ?2
                             AND mailbox = ?13 AND NOT added)",
    )?;
    for new in rows {
        let (m, part) = (&new.row, new.text_part.as_ref());
        insert.execute(params![
            m.uid,
            m.body_key,
            m.received.timestamp(),
            m.received.offset().local_minus_utc(),
            m.unread,
            m.sender,
            m.subject,
            part.is_none().then_some(""),
            part.map(|p| &p.section),
            part.map(|p| p.encoding.label()),
            part.map(|p| &p.charset),
            part.map(|p| p.html),
            folder,
            m.thread,
            m.from_me,
            m.answered,
            account,
            m.from,
            m.to,
            m.attachments.stored(),
            m.root,
            m.starred,
        ])?;
        told_labels::write_row(connection, account, m)?;
    }

    drop(insert);
    correspondence::learn(connection, key, rows)
}
