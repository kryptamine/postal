use std::{collections::HashSet, error::Error, ops::ControlFlow};

use chrono::Local;

use crate::{
    account::xdg,
    cache::{Listed, Reader},
    cli::answer::{Answer, Answers},
    cli::args::{LIMIT, MessageSearch},
    cli::thread_rows::{self, ThreadRows},
    domain::folder::Role,
    domain::left_out::LeftOut,
    domain::query::Query,
    domain::thread::Key,
};

/// `postal message search`: the newest Threads with a Message matching the
/// Query, words and operators, as the TUI's Search finds them (ADR 0023,
/// ADR 0031), newest first. Those of Trash and Spam are listed when there
/// are no others, else a note counts them (ADR 0044).
impl Answers for MessageSearch {
    fn answer(&self) -> Result<Answer, Box<dyn Error>> {
        let query = Query::parse(&self.query, Local::now());
        if query.terms.is_empty() {
            return Err("the Query has no word or operator to search by".into());
        }

        let reader = Reader::open(&xdg::cache_dir()?)?;
        let mut threads = ThreadRows::new(self.limit.unwrap_or(LIMIT));
        reader.matching(&query, |listed| threads.visit(listed))?;
        let mut rows = threads.into_rows();
        let mut note = None;
        if rows.is_empty() {
            let mut threads = ThreadRows::new(self.limit.unwrap_or(LIMIT));
            reader.excluded(&query, |listed, _| threads.visit(listed))?;
            rows = threads.into_rows();
        } else {
            let mut threads = HashSet::new();
            let (mut trash, mut spam) = (false, false);
            reader.excluded(&query, |listed, role| {
                trash |= role == Role::Trash;
                spam |= role == Role::Spam;
                let Listed {
                    account,
                    thread,
                    root,
                    body_key,
                    ..
                } = listed;
                threads.insert(Key::new(account, thread, root, body_key));
                ControlFlow::Continue(())
            })?;

            let left_out = LeftOut {
                threads: threads.len(),
                capped: false,
                trash,
                spam,
            };

            note = (left_out.threads > 0)
                .then(|| format!("{left_out}: add {} to list them", left_out.operators()));
        }

        let mut answer = Answer::new(&rows, thread_rows::table(&rows))?;
        answer.note = note;
        Ok(answer)
    }
}
