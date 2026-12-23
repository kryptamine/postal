use rusqlite::{Connection, OptionalExtension, params};

use super::{Cache, Error};
use crate::domain::folder_name::FolderName;

/// How a write of what was fetched by UID ended.
#[must_use = "a renumbered Folder took nothing"]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Written {
    Done,
    /// Nothing: another connection cached the Folder under a new UIDVALIDITY
    /// meanwhile.
    Renumbered,
}

impl Cache {
    /// Runs `write` in one transaction, unless the UIDs of `folder` read
    /// under `uid_validity` no longer name its rows.
    pub(super) fn write_under(
        &self,
        folder: &FolderName,
        uid_validity: u32,
        write: impl Fn(&Connection) -> rusqlite::Result<()>,
    ) -> Result<Written, Error> {
        self.write(|connection| {
            let transaction = connection.unchecked_transaction()?;
            let held = transaction
                .prepare_cached(
                    "SELECT uid_validity FROM mailbox WHERE account = ?1 AND name = ?2",
                )?
                .query_row(params![self.email(), folder], |row| {
                    row.get::<_, Option<u32>>(0)
                })
                .optional()?
                .flatten();
            if held != Some(uid_validity) {
                tracing::info!("{folder} was renumbered under a fetch: none written");
                return Ok(Written::Renumbered);
            }

            write(&transaction)?;
            transaction.commit()?;
            Ok(Written::Done)
        })
    }
}
