use std::path::Path;

use crate::domain::address::Address;

use super::{Error, schema};

/// Every table that names an Account in `account`. The passes go with the
/// Correspondents they learnt, so a relinked Account reads them again.
const TABLES: [&str; 9] = [
    "mailbox",
    "message",
    "thread_message",
    "body",
    "flag_change",
    "moved",
    "correspondence",
    "sent_pass",
    "envelope_pass",
];

/// Deletes every row of the Account `email` from the Cache in `dir`.
pub fn forget(dir: &Path, email: &Address) -> Result<(), Error> {
    let (mut connection, _) = schema::open(dir)?;
    let transaction = connection.transaction()?;
    for table in TABLES {
        transaction.execute(
            &format!("DELETE FROM {table} WHERE account = ?1"),
            [email.as_str()],
        )?;
    }

    transaction.commit()?;
    Ok(())
}
