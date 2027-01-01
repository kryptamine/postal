use rusqlite::{OptionalExtension, params};

use super::{Cache, Error, told_labels};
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

pub enum LabelsWritten {
    Changed,
    Same,
    /// Nothing is written: a Label left the server since the round began, and
    /// what was read may name it.
    Stale,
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

    /// Notes that the Labels of every Message are to be read, as `known` says.
    pub fn begin_labels(&self, known: &KnownLabels) -> Result<(), Error> {
        self.write(|connection| {
            connection
                .execute(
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
                )
                .map(drop)
        })
    }

    /// Writes the Labels `read` and how far they are `known`, in one
    /// transaction.
    pub fn write_known_labels(
        &self,
        known: &KnownLabels,
        read: &[MessageLabels],
    ) -> Result<LabelsWritten, Error> {
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let begun = transaction.execute(
                "UPDATE label_sync SET modseq = ?2, below = ?3 WHERE account = ?1",
                params![self.email(), known.modseq, known.below],
            )?;
            if begun == 0 {
                return Ok(LabelsWritten::Stale);
            }

            let mut changed = false;
            for message in read {
                let account = self.email().as_str();
                changed |= told_labels::write(&transaction, account, message)?;
            }

            transaction.commit()?;
            Ok(if changed {
                LabelsWritten::Changed
            } else {
                LabelsWritten::Same
            })
        })
    }
}
