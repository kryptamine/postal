use std::{collections::HashMap, ops::ControlFlow};

use chrono::Local;
use nucleo_matcher::{
    Config, Matcher, Utf32String,
    pattern::{CaseMatching, Pattern},
};

use crate::{
    cache::Reader,
    domain::folder::Role,
    domain::left_out::LeftOut,
    domain::query::Query,
    domain::thread::Key,
    ui::list::search::LIMIT,
    ui::list::words_pattern::{pattern, scores},
};

/// How a Thread's Messages matched, the best of them last.
#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Verdict {
    /// Only in a body, which nucleo cannot score: the Thread is listed.
    #[default]
    Unscored,
    /// Only ignoring case, which smart case drops.
    CaseFailed,
    Scored,
}

/// What a Thread's Messages in Trash and Spam came to.
#[derive(Default)]
struct Found {
    verdict: Verdict,
    trash: bool,
    spam: bool,
}

/// The Threads `query` matches in Trash and Spam, as a Search listing them
/// would show: among the newest `LIMIT` Messages, and by smart case.
pub fn count(reader: &Reader, query: &str) -> LeftOut {
    let query = Query::parse(query, Local::now());
    let words = query.ranked();
    let smart = pattern(&words, CaseMatching::Smart);
    let ignoring =
        (words.chars().any(char::is_uppercase)).then(|| pattern(&words, CaseMatching::Ignore));
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut threads: HashMap<_, Found> = HashMap::new();
    let (mut read, mut capped) = (0, false);
    let visited = reader.excluded(&query, |listed, role| {
        if read == LIMIT {
            capped = true;
            return ControlFlow::Break(());
        }

        read += 1;
        let text = Utf32String::from(listed.ranked);
        let mut by = |pattern: &Pattern| scores(pattern, &text, &mut matcher);
        let verdict = if by(&smart) {
            Verdict::Scored
        } else if ignoring.as_ref().is_some_and(by) {
            Verdict::CaseFailed
        } else {
            Verdict::Unscored
        };

        let key = Key::new(listed.account, listed.thread, listed.root, listed.body_key);
        let found = threads.entry(key).or_default();
        found.verdict = found.verdict.max(verdict);
        found.trash |= role == Role::Trash;
        found.spam |= role == Role::Spam;
        ControlFlow::Continue(())
    });

    if let Err(error) = visited {
        tracing::warn!("counting the matches in Trash and Spam failed: {error}");
        threads.clear();
    }

    let mut left_out = LeftOut {
        capped,
        ..LeftOut::NONE
    };

    let listed = |found: &&Found| found.verdict != Verdict::CaseFailed;
    for found in threads.values().filter(listed) {
        left_out.threads += 1;
        left_out.trash |= found.trash;
        left_out.spam |= found.spam;
    }

    left_out
}
