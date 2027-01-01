use rusqlite::{Connection, params};

use super::{Cache, Error, labels, off_label, told_labels};
use crate::domain::{
    folder_name::FolderName, label_change::LabelChange, label_folder::LabelFolder,
    message_labels::MessageLabels,
};

impl Cache {
    /// Makes each of `changes` and queues it for the server; a Message whose
    /// Label goes leaves the Label's Folder. Returns those that changed
    /// anything, for an Undo.
    pub fn change_labels(&self, changes: &[LabelChange]) -> Result<Vec<LabelChange>, Error> {
        let account = self.email().as_str();
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let mut made = Vec::new();
            for change in changes {
                let (key, name) = (change.key, change.label.name());
                let folder = self.key(change.label.folder());
                let mut cached = labels::cached(&transaction, account, key)?;
                if cached.contains(name) == change.added {
                    continue;
                }

                if change.added {
                    off_label::put_back(&transaction, folder, key)?;
                } else if !off_label::take(&transaction, folder, key)? {
                    continue;
                }

                cached.set(name, change.added);
                labels::replace(&transaction, account, key, &cached)?;
                transaction
                    .prepare_cached(
                        "INSERT OR REPLACE INTO label_change (account, key, mailbox, added)
                         VALUES (?1, ?2, ?3, ?4)",
                    )?
                    .execute(params![account, key, change.label, change.added])?;
                made.push(change.clone());
            }

            self.give_hues(&transaction)?;
            transaction.commit()?;
            Ok(made)
        })
    }

    /// Every Label of the Account, one the server has yet to make too; none
    /// off Gmail, which alone names a Message's Thread.
    pub fn labels(&self) -> Result<Vec<LabelFolder>, Error> {
        Ok(all(&self.connection(), self.email().as_str())?)
    }

    /// Every change the server has yet to take, those of one Label and one
    /// kind together.
    pub fn pending_labels(&self) -> Result<Vec<LabelChange>, Error> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT key, mailbox, added FROM label_change WHERE account = ?1
             ORDER BY mailbox, added, key",
        )?;
        let pending = statement
            .query_map([self.email()], |row| {
                Ok(LabelChange {
                    key: row.get(0)?,
                    label: row.get(1)?,
                    added: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(pending)
    }

    /// The server took `changes`; one changed back since stays queued.
    pub fn labels_sent(&self, changes: &[LabelChange]) -> Result<(), Error> {
        let account = self.email().as_str();
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            for change in changes {
                unqueue(&transaction, account, change)?;
                let folder = self.key(change.label.folder());
                off_label::sent(&transaction, folder, change.key, change.added)?;
            }

            transaction.commit()
        })
    }

    /// Drops `changes`, refused, for the Labels the server `told`; a Message
    /// it told nothing of has the change taken back.
    pub fn labels_refused(
        &self,
        changes: &[LabelChange],
        told: &[MessageLabels],
    ) -> Result<(), Error> {
        let account = self.email().as_str();
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            for change in changes {
                // Changed back since: that is still to be sent.
                if !unqueue(&transaction, account, change)? {
                    continue;
                }

                off_label::refused(&transaction, self.key(change.label.folder()), change.key)?;
                if let Some(told) = told.iter().find(|m| m.body_key == change.key) {
                    told_labels::write(&transaction, account, told)?;
                } else {
                    let mut cached = labels::cached(&transaction, account, change.key)?;
                    cached.set(change.label.name(), !change.added);
                    labels::replace(&transaction, account, change.key, &cached)?;
                }
            }

            transaction.commit()
        })
    }
}

/// Drops `change` from the queue; false when it is not in it any more.
fn unqueue(connection: &Connection, account: &str, change: &LabelChange) -> rusqlite::Result<bool> {
    let dropped = connection
        .prepare_cached(
            "DELETE FROM label_change
             WHERE account = ?1 AND key = ?2 AND mailbox = ?3 AND added = ?4",
        )?
        .execute(params![account, change.key, change.label, change.added])?;
    Ok(dropped > 0)
}

pub(super) fn all(connection: &Connection, account: &str) -> rusqlite::Result<Vec<LabelFolder>> {
    // Read at once: the sync takes a change off the queue as soon as
    // its Folder is listed.
    let mut statement = connection.prepare_cached(
        "SELECT name FROM (
             SELECT name FROM mailbox WHERE account = ?1
             UNION SELECT mailbox FROM label_change WHERE account = ?1 AND added)
         WHERE EXISTS (SELECT 1 FROM message WHERE account = ?1 AND thread IS NOT NULL)
         ORDER BY name",
    )?;
    let folders: Vec<FolderName> = statement
        .query_map([account], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(folders.into_iter().filter_map(LabelFolder::of).collect())
}
