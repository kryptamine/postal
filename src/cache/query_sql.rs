//! A Query as the SQL that reads its matches: see
//! docs/adr/0031-the-query-takes-operators.md.

use std::{fmt::Write, ops::ControlFlow};

use rusqlite::{Connection, Row, ToSql};

use super::{Error, labels};
use crate::domain::query::{Field, Kind, Query, Term};

/// What a word without an operator matches: `from_line` and `to_line` are
/// for the operators alone.
const ANY: &str = "{sender subject snippet recipients body}";

/// A statement reading some columns of the `message m` rows matching a
/// Query in some Folders, newest first, with what it binds.
pub(super) struct Select {
    sql: String,
    /// Each by its parameter.
    binds: Vec<(String, String)>,
}

impl Select {
    /// `columns` of the rows matching `query` in `places`, each an Account's
    /// address and a Folder; with `kept`, a flag term also lets those rows in.
    pub fn new(
        connection: &Connection,
        columns: &str,
        (query, kept): (&Query, Option<&[i64]>),
        places: &[(&str, &str)],
    ) -> Result<Self, Error> {
        let (held, shunned) = (phrases(query, false), phrases(query, true));
        let (matching, excluded) = match (held.is_empty(), shunned.is_empty()) {
            (_, true) => (held.join(" AND "), String::new()),
            (true, false) => (String::new(), shunned.join(" OR ")),
            (false, false) => {
                let (held, shunned) = (held.join(" AND "), shunned.join(" OR "));
                (format!("({held}) NOT ({shunned})"), String::new())
            }
        };

        let worded = !matching.is_empty();
        let mut select = if worded {
            let sql = format!(
                "SELECT {columns} FROM message_text JOIN message m ON m.rowid = message_text.rowid
                 WHERE message_text MATCH :matching"
            );
            let binds = vec![(":matching".to_owned(), matching)];
            Self { sql, binds }
        } else {
            // By the primary key the planner sorts every row of the Folders,
            // 275 ms at 500,000 for `is:unread`; by rowid it stops at `N`.
            let sql = format!("SELECT {columns} FROM message m NOT INDEXED WHERE true");
            let binds = Vec::new();
            Self { sql, binds }
        };

        select.sql.push_str(
            " AND (m.account, m.mailbox) IN
              (SELECT value ->> 0, value ->> 1 FROM json_each(:places))",
        );
        select.bind(":places", json(places));
        if !excluded.is_empty() {
            select.sql.push_str(
                " AND m.rowid NOT IN
                  (SELECT rowid FROM message_text WHERE message_text MATCH :excluded)",
            );
            select.bind(":excluded", excluded);
        }

        let flagged = query.terms.iter().any(|t| t.kind.is_flag());
        let kept = kept.filter(|_| flagged);
        if let Some(kept) = kept {
            select.bind(":kept", json(kept));
        }

        let let_in = if kept.is_some() {
            " OR m.rowid IN (SELECT value FROM json_each(:kept))"
        } else {
            ""
        };

        for term in &query.terms {
            select.clause(connection, worded, term, let_in)?;
        }

        write!(select.sql, " ORDER BY {} DESC", rowid(worded)).ok();
        Ok(select)
    }

    pub fn rows(
        &self,
        connection: &Connection,
        mut each: impl FnMut(&Row<'_>) -> Result<ControlFlow<()>, Error>,
    ) -> Result<(), Error> {
        let mut params: Vec<(&str, &dyn ToSql)> = Vec::new();
        for (parameter, value) in &self.binds {
            params.push((parameter, value));
        }

        let mut statement = connection.prepare_cached(&self.sql)?;
        let mut rows = statement.query(&*params)?;
        while let Some(row) = rows.next()? {
            if each(row)?.is_break() {
                break;
            }
        }

        Ok(())
    }

    fn bind(&mut self, parameter: &str, value: String) {
        self.binds.push((parameter.to_owned(), value));
    }

    /// Appends the `AND` clause of a term on `message m` that is no words; a
    /// flag's also takes `let_in`, the rows it keeps. A date is on the rowid,
    /// the arrival second shifted left 24 bits, so FTS5 reads only that range.
    fn clause(
        &mut self,
        connection: &Connection,
        worded: bool,
        term: &Term,
        let_in: &str,
    ) -> Result<(), Error> {
        let rowid = rowid(worded);
        let shifted = |second: i64| second.saturating_mul(1 << 24);
        let condition = match &term.kind {
            Kind::Unread(unread) => format!("m.unread = {}", i32::from(*unread)),
            Kind::Starred => "m.starred".to_owned(),
            Kind::Attachment => "m.attachments <> ''".to_owned(),
            Kind::Before(second) => format!("{rowid} < {}", shifted(*second)),
            Kind::After(second) => format!("{rowid} >= {}", shifted(*second)),
            Kind::Label(name) => self.labelled(worded, &labels::under(connection, name)?),
            // Words are matched, and Folders and Accounts are the places.
            Kind::Words { .. } | Kind::Folder(_) | Kind::Account(_) => return Ok(()),
        };

        let not = if term.negated { "NOT " } else { "" };
        let kept = if term.kind.is_flag() { let_in } else { "" };
        write!(self.sql, " AND ({not}({condition}){kept})").ok();
        Ok(())
    }

    /// Whether a row is under one of the Labels `names`. The rows come from
    /// the Label's side: read from the Messages', a Label on few of them
    /// costs a probe of all.
    fn labelled(&mut self, worded: bool, names: &[String]) -> String {
        // As while a name is typed: with no row to find, no words are read.
        if names.is_empty() {
            return "false".to_owned();
        }

        let parameter = format!(":label{}", self.binds.len());
        self.bind(&parameter, json(names));
        // `+` keeps the planner from asking FTS5 for each of the Label's
        // rows, over 3 s for a common word.
        let plus = if worded { "+" } else { "" };
        format!(
            "{plus}m.rowid IN
             (SELECT held.rowid FROM label CROSS JOIN message held
              ON held.account = label.account AND held.body_key = label.key
              WHERE label.name IN (SELECT value FROM json_each({parameter})))"
        )
    }
}

/// What a Query is ordered and its dates are cut by.
const fn rowid(worded: bool) -> &'static str {
    if worded {
        "message_text.rowid"
    } else {
        "m.rowid"
    }
}

/// The words the terms `negated`, or not, ask for, each an FTS5 quoted
/// prefix behind its column, so no input reaches the query syntax.
fn phrases(query: &Query, negated: bool) -> Vec<String> {
    let mut phrases = Vec::new();
    for term in query.terms.iter().filter(|t| t.negated == negated) {
        let Kind::Words {
            field,
            words,
            phrase,
        } = &term.kind
        else {
            continue;
        };

        let column = match field {
            Field::Any => ANY,
            Field::From => "from_line",
            Field::To => "to_line",
            Field::Subject => "subject",
        };

        let quoted = |text: &str| format!("{column} : \"{text}\"*");
        if *phrase {
            phrases.push(quoted(&words.join(" ")));
        } else {
            phrases.extend(words.iter().map(|word| quoted(word)));
        }
    }

    phrases
}

fn json(value: &(impl serde::Serialize + ?Sized)) -> String {
    serde_json::to_string(value).unwrap_or_default()
}
