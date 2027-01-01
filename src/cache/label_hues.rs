//! The colour each Label keeps: see
//! docs/adr/0050-a-label-keeps-the-colour-it-was-given.md.

use rusqlite::{Connection, params};

use super::{Cache, Error, label_queue};
use crate::domain::label_hues::LabelHues;

impl Cache {
    pub fn label_hues(&self) -> Result<LabelHues, Error> {
        Ok(read(&self.connection(), self.email().as_str())?)
    }

    /// Whether the colours may have changed since the last call, of any
    /// Account; true at the first.
    pub fn take_new_hues(&self) -> bool {
        self.new_hues().replace(false)
    }

    /// Gives each Label without a colour one and frees those of Labels gone;
    /// no other changes.
    pub(super) fn give_hues(&self, connection: &Connection) -> rusqlite::Result<()> {
        let account = self.email().as_str();
        let labels = label_queue::all(connection, account)?;
        // None are known without a Message: the colours given wait for one.
        if labels.is_empty() {
            return Ok(());
        }

        let mut hues = read(connection, account)?;
        for family in hues.take_gone(&labels) {
            connection
                .prepare_cached("DELETE FROM label_hue WHERE account = ?1 AND family = ?2")?
                .execute(params![account, family])?;
            self.new_hues().set(true);
        }

        for label in &labels {
            let Some((family, hue)) = hues.give(label.name()) else {
                continue;
            };

            connection
                .prepare_cached("INSERT INTO label_hue (account, family, hue) VALUES (?1, ?2, ?3)")?
                .execute(params![account, family, hue])?;
            self.new_hues().set(true);
        }

        Ok(())
    }
}

fn read(connection: &Connection, account: &str) -> rusqlite::Result<LabelHues> {
    connection
        .prepare_cached("SELECT family, hue FROM label_hue WHERE account = ?1")?
        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}
