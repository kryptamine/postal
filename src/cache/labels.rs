use rusqlite::{Connection, params};

use crate::domain::message::Message;

/// The Labels of the Message whose Account and body key the columns name,
/// as `Labels` stores them. A literal, so a window allocates nothing.
macro_rules! labels_of {
    ($account:literal, $key:literal) => {
        concat!(
            "coalesce((SELECT group_concat(name || char(10), '' ORDER BY name COLLATE NOCASE, name)
                       FROM label WHERE label.account = ",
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
    if message.thread.is_none() {
        return Ok(());
    }

    connection
        .prepare_cached("DELETE FROM label WHERE account = ?1 AND key = ?2")?
        .execute(params![account, message.body_key])?;
    let mut insert =
        connection.prepare_cached("INSERT INTO label (account, key, name) VALUES (?1, ?2, ?3)")?;
    for name in message.labels.iter() {
        insert.execute(params![account, message.body_key, name])?;
    }

    Ok(())
}
