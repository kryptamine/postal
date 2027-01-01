use rusqlite::{Connection, params};

use crate::domain::{body_key::BodyKey, label_folder, labels::Labels};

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

/// Puts `labels` in place of those cached under `key`; false, with nothing
/// written, when they are the same.
pub(super) fn replace(
    connection: &Connection,
    account: &str,
    key: BodyKey,
    labels: &Labels,
) -> rusqlite::Result<bool> {
    if cached(connection, account, key)? == *labels {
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

/// Every name on a cached Message that `label:` finds by `wanted`. Judged here
/// and not in SQL: `SQLite` folds the case of ASCII alone.
pub(super) fn under(connection: &Connection, wanted: &str) -> rusqlite::Result<Vec<String>> {
    // `DISTINCT` reads every row, 14 ms at 500,000; this seeks name to name.
    let mut statement = connection.prepare_cached(
        "WITH RECURSIVE held (name) AS (
             SELECT min(name) FROM label
             UNION ALL
             SELECT (SELECT min(name) FROM label WHERE name > held.name) FROM held
             WHERE held.name IS NOT NULL)
         SELECT name FROM held WHERE name IS NOT NULL",
    )?;
    let mut rows = statement.query([])?;
    let mut under = Vec::new();
    while let Some(row) = rows.next()? {
        let name: String = row.get(0)?;
        if label_folder::is_under(&name, wanted) {
            under.push(name);
        }
    }

    Ok(under)
}

pub(super) fn cached(
    connection: &Connection,
    account: &str,
    key: BodyKey,
) -> rusqlite::Result<Labels> {
    let mut cached = Labels::default();
    let mut names =
        connection.prepare_cached("SELECT name FROM label WHERE account = ?1 AND key = ?2")?;
    let mut rows = names.query(params![account, key])?;
    while let Some(row) = rows.next()? {
        cached.add(row.get_ref(0)?.as_str()?);
    }

    Ok(cached)
}
