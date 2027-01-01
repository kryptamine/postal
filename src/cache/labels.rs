use rusqlite::{Connection, params};

use crate::domain::{body_key::BodyKey, labels::Labels, message::Message};

/// The Labels of the Message whose Account and body key the columns name,
/// one a line. A literal, so a window allocates nothing.
macro_rules! labels_of {
    ($account:literal, $key:literal) => {
        concat!(
            "coalesce((SELECT group_concat(name, char(10)) FROM label WHERE label.account = ",
            $account,
            " AND label.key = ",
            $key,
            "), '')"
        )
    };
}

pub(super) use labels_of;

/// Keeps the Labels the server just gave `message`, in place of those it had;
/// nothing for a Message of another server than Gmail.
pub(super) fn write(
    connection: &Connection,
    account: &str,
    message: &Message<()>,
) -> rusqlite::Result<()> {
    if message.thread.is_some() {
        replace(connection, account, message.body_key, &message.labels)?;
    }

    Ok(())
}

/// Puts `labels` in place of those cached under `key`; false, with nothing
/// written, when they are the same.
pub(super) fn replace(
    connection: &Connection,
    account: &str,
    key: BodyKey,
    labels: &Labels,
) -> rusqlite::Result<bool> {
    let mut cached = Labels::default();
    let mut names =
        connection.prepare_cached("SELECT name FROM label WHERE account = ?1 AND key = ?2")?;
    let mut rows = names.query(params![account, key])?;
    while let Some(row) = rows.next()? {
        cached.add(row.get_ref(0)?.as_str()?);
    }

    if cached == *labels {
        return Ok(false);
    }

    connection
        .prepare_cached("DELETE FROM label WHERE account = ?1 AND key = ?2")?
        .execute(params![account, key])?;
    let mut insert =
        connection.prepare_cached("INSERT INTO label (account, key, name) VALUES (?1, ?2, ?3)")?;
    for name in labels.iter() {
        insert.execute(params![account, key, name])?;
    }

    Ok(true)
}
