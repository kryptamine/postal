use chrono::{DateTime, FixedOffset};
use rusqlite::{OptionalExtension, params};

use super::{Error, OnServer, Reader, labels::labels_of, received::received};
use crate::{
    domain::attachment::Attachments, domain::body_key::BodyKey, domain::folder::Role,
    domain::folder_name::FolderName, domain::labels::Labels, domain::message_ref::MessageRef,
    domain::root_id::RootId, domain::thread_id::ThreadId,
};

/// One Message as the Cache holds it, with its body when cached.
pub struct MessageRow {
    /// `None` for one only All Mail held when its Thread was last read.
    pub on_server: Option<OnServer>,
    pub thread: Option<ThreadId>,
    pub root: Option<RootId>,
    /// As `Message::from` and `Message::to` hold them.
    pub from: String,
    pub to: String,
    pub subject: String,
    pub received: DateTime<FixedOffset>,
    pub attachments: Attachments,
    pub labels: Labels,
    pub raw: Option<Vec<u8>>,
}

impl Reader {
    /// `account`'s Message `key`: its copy outside Trash and Spam first,
    /// else the one its Thread holds; `None` when the Cache has neither.
    pub fn message(&self, account: &str, key: BodyKey) -> Result<Option<MessageRow>, Error> {
        let found = self
            .connection
            .query_row(
                concat!(
                "SELECT *, (SELECT uid_validity FROM mailbox WHERE account = ?1 AND name = mailbox), ",
                labels_of!("?1", "?2"),
                "
                 FROM (
                     SELECT thread, root, received, received_offset, from_line, to_line,
                            subject, attachments, mailbox, uid
                     FROM message WHERE account = ?1 AND body_key = ?2
                     UNION ALL
                     SELECT thread, NULL, received, received_offset, from_line, to_line,
                            subject, attachments, NULL, NULL
                     FROM thread_message WHERE account = ?1 AND key = ?2)
                 ORDER BY mailbox IS NULL,
                          mailbox IN (SELECT name FROM mailbox
                                      WHERE account = ?1 AND role IN (?3, ?4))
                 LIMIT 1"),
                params![account, key, Role::Trash.label(), Role::Spam.label()],
                |row| {
                    let place: Option<FolderName> = row.get(8)?;
                    let on_server = match place {
                        Some(folder) => Some(OnServer {
                            message: MessageRef {
                                folder,
                                uid: row.get(9)?,
                            },
                            uid_validity: row.get(10)?,
                        }),
                        None => None,
                    };

                    Ok(MessageRow {
                        on_server,
                        thread: row.get(0)?,
                        root: row.get(1)?,
                        received: received(row, 2)?,
                        from: row.get(4)?,
                        to: row.get(5)?,
                        subject: row.get(6)?,
                        attachments: row.get(7)?,
                        labels: row.get(11)?,
                        raw: None,
                    })
                },
            )
            .optional()?;
        let Some(mut found) = found else {
            return Ok(None);
        };

        found.raw = self.body(account, key)?;
        Ok(Some(found))
    }
}
