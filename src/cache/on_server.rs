use rusqlite::{OptionalExtension, params};

use super::{Error, Reader};
use crate::{
    domain::attachment::Attachments, domain::body_key::BodyKey, domain::folder::Role,
    domain::message_ref::MessageRef,
};

/// Where the server holds a cached Message.
pub struct OnServer {
    pub message: MessageRef,
    /// What the UID was cached under: under another it names another Message.
    pub uid_validity: u32,
    pub attachments: Attachments,
}

impl Reader {
    /// `account`'s Message `key`, its copy outside Trash and Spam first;
    /// `None` when no cached Folder holds it.
    pub fn on_server(&self, account: &str, key: BodyKey) -> Result<Option<OnServer>, Error> {
        Ok(self
            .connection
            .query_row(
                "SELECT m.mailbox, m.uid, b.uid_validity, m.attachments
                 FROM message m JOIN mailbox b ON b.account = m.account AND b.name = m.mailbox
                 WHERE m.account = ?1 AND m.body_key = ?2 AND b.uid_validity IS NOT NULL
                 ORDER BY b.role IS NOT NULL AND b.role IN (?3, ?4)
                 LIMIT 1",
                params![account, key, Role::Trash.label(), Role::Spam.label()],
                |row| {
                    let mut attachments = Attachments::default();
                    attachments.stored_mut().push_str(row.get_ref(3)?.as_str()?);
                    Ok(OnServer {
                        message: MessageRef {
                            folder: row.get(0)?,
                            uid: row.get(1)?,
                        },
                        uid_validity: row.get(2)?,
                        attachments,
                    })
                },
            )
            .optional()?)
    }
}
