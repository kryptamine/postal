//! The Labels the server tells, which yield to the changes still queued for
//! it: docs/adr/0049-gmail-labels-by-x-gm-labels-through-all-mail.md.

use rusqlite::{Connection, params};

use super::labels;
use crate::domain::{label_folder::LabelFolder, message::Message, message_labels::MessageLabels};

/// Keeps the Labels the server just gave `message`, in place of those it had;
/// nothing for a Message of another server than Gmail.
pub(super) fn write_row(
    connection: &Connection,
    account: &str,
    message: &Message<()>,
) -> rusqlite::Result<()> {
    if message.thread.is_none() {
        return Ok(());
    }

    let told = MessageLabels {
        body_key: message.body_key,
        labels: message.labels.clone(),
    };
    write(connection, account, &told).map(drop)
}

/// False, with nothing written, when the Message has those Labels already.
pub(super) fn write(
    connection: &Connection,
    account: &str,
    told: &MessageLabels,
) -> rusqlite::Result<bool> {
    let mut labels = told.labels.clone();
    let mut queued = connection.prepare_cached(
        "SELECT mailbox, added FROM label_change WHERE account = ?1 AND key = ?2",
    )?;
    let mut rows = queued.query(params![account, told.body_key])?;
    while let Some(row) = rows.next()? {
        let label: LabelFolder = row.get(0)?;
        labels.set(label.name(), row.get(1)?);
    }

    labels::replace(connection, account, told.body_key, &labels)
}
