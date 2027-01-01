use rusqlite::{OptionalExtension, params};

use super::{Cache, Error, labels};
use crate::{domain::message_labels::MessageLabels, domain::uid::Uid};

/// How far the Labels of the Messages in one Folder are known.
pub struct KnownLabels {
    pub folder: String,
    pub uid_validity: u32,
    /// Changes are asked for since this mod-sequence.
    pub modseq: u64,
    /// Labels below this UID are still to read; `None` once none are.
    pub below: Option<Uid>,
}

impl Cache {
    pub fn known_labels(&self) -> Result<Option<KnownLabels>, Error> {
        let known = self
            .connection()
            .prepare_cached(
                "SELECT mailbox, uid_validity, modseq, below FROM label_sync
                 WHERE account = ?1",
            )?
            .query_row([self.email()], |row| {
                Ok(KnownLabels {
                    folder: row.get(0)?,
                    uid_validity: row.get(1)?,
                    modseq: row.get(2)?,
                    below: row.get(3)?,
                })
            })
            .optional()?;
        Ok(known)
    }

    /// Writes the Labels `read` and how far they are `known`, in one
    /// transaction; returns whether a Message has others than before.
    pub fn write_known_labels(
        &self,
        known: &KnownLabels,
        read: &[MessageLabels],
    ) -> Result<bool, Error> {
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let mut changed = false;
            for message in read {
                let account = self.email().as_str();
                changed |=
                    labels::replace(&transaction, account, message.body_key, &message.labels)?;
            }

            transaction.execute(
                "INSERT OR REPLACE INTO label_sync
                 (account, mailbox, uid_validity, modseq, below)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    self.email(),
                    known.folder,
                    known.uid_validity,
                    known.modseq,
                    known.below
                ],
            )?;
            transaction.commit()?;
            Ok(changed)
        })
    }
}
