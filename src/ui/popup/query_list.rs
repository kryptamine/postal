use std::{cmp::Reverse, ops::Range};

use crossterm::event::KeyEvent;
use nucleo_matcher::{Config, Matcher, Utf32String, pattern::CaseMatching};

use crate::{
    ui::exit::Exit,
    ui::input::field::{self, Stroke},
    ui::input::keymap::{Hint, Key},
    ui::input::step::Step,
    ui::input::travel::Travel,
    ui::list::selection::Selection,
    ui::list::words_pattern::pattern,
    ui::popup::layer_act::Act,
};

/// The hint of the keys that `QueryList::key` selects with.
pub const SELECT: Hint = Hint {
    keys: "↑↓ ^n/^p",
    description: "select",
};

/// What a popup's rows are narrowed by.
pub struct Entry {
    /// What the Query matches.
    pub haystack: Utf32String,
    /// Entries stay in the order of their sections, whatever matches better.
    pub section: usize,
}

/// The rows of a popup as indices into its entries, narrowed by a typed
/// Query, and the one selected.
pub struct QueryList {
    entries: Vec<Entry>,
    query: String,
    /// Indices into `entries`, by section, then best match first; all of
    /// them, in order, for an empty Query.
    hits: Vec<usize>,
    /// Index into `hits`.
    selection: Selection,
    matcher: Matcher,
    case: CaseMatching,
}

/// What a key left to the popup.
pub enum Pressed {
    Enter,
    Done(Act),
}

impl QueryList {
    pub fn empty(case: CaseMatching) -> Self {
        Self {
            entries: Vec::new(),
            query: String::new(),
            hits: Vec::new(),
            selection: Selection::default(),
            matcher: Matcher::new(Config::DEFAULT),
            case,
        }
    }

    /// Lists `entries`, in order of their sections, in place of those before;
    /// the Query is kept, and the entry `selected`, when it matches.
    pub fn list(&mut self, entries: Vec<Entry>, selected: Option<usize>) {
        self.entries = entries;
        self.rematch();
        let row = selected.and_then(|entry| self.row_of(entry));
        self.selection.moved(row.unwrap_or(0));
    }

    /// Every character is the Query's, a space too.
    pub fn key(&mut self, key: KeyEvent) -> Pressed {
        let is = |keys: [Key; 2]| keys.into_iter().any(|k| k.matches(key));
        if is([Key::Down, Key::Ctrl("n")]) {
            self.selection.down(self.hits.len());
        } else if is([Key::Up, Key::Ctrl("p")]) {
            self.selection.up();
        } else {
            match field::stroke(key) {
                Some(Stroke::Change(change)) => {
                    if change.apply(&mut self.query) {
                        self.rematch();
                        self.selection.go_to(0);
                    }
                }
                Some(Stroke::Submit) => return Pressed::Enter,
                Some(Stroke::Back) => return Pressed::Done(Act::Close(Step::Stay)),
                Some(Stroke::Cancel) => return Pressed::Done(Act::Step(Step::Exit(Exit::Quit))),
                None => {}
            }
        }

        Pressed::Done(Act::Stay)
    }

    pub const fn wheel(&mut self, travel: Travel) {
        self.selection.wheel(travel);
    }

    /// Lists every entry again, the selected one kept.
    pub fn clear_query(&mut self) {
        let selected = self.chosen();
        self.query.clear();
        self.rematch();
        if let Some(entry) = selected {
            self.select(entry);
        }
    }

    /// False when the Query leaves `entry` out.
    pub fn select(&mut self, entry: usize) -> bool {
        let row = self.row_of(entry);
        if let Some(row) = row {
            self.selection.go_to(row);
        }

        row.is_some()
    }

    /// The selected entry; `None` while the Query matches none.
    pub fn chosen(&self) -> Option<usize> {
        self.hits.get(self.row()).copied()
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn hits(&self) -> &[usize] {
        &self.hits
    }

    pub fn section(&self, entry: usize) -> usize {
        self.entries[entry].section
    }

    /// The selected one of `hits`.
    pub const fn row(&self) -> usize {
        self.selection.row()
    }

    /// The first line shown, a popup's headings counted too.
    pub const fn top(&self) -> usize {
        self.selection.top()
    }

    /// Brings the window, `fitting` lines tall, in range of the `all` lines,
    /// with `lines` in it.
    pub fn settle(&mut self, lines: Range<usize>, all: usize, fitting: usize) {
        self.selection.settle(lines, all, fitting);
    }

    fn row_of(&self, entry: usize) -> Option<usize> {
        self.hits.iter().position(|&hit| hit == entry)
    }

    fn rematch(&mut self) {
        let pattern = pattern(&self.query, self.case);
        let mut scored: Vec<(usize, Reverse<u32>, usize)> = Vec::new();
        for (i, entry) in self.entries.iter().enumerate() {
            let score = pattern.score(entry.haystack.slice(..), &mut self.matcher);
            scored.extend(score.map(|score| (entry.section, Reverse(score), i)));
        }

        // A tie keeps the listed order.
        scored.sort_unstable();
        self.hits = scored.into_iter().map(|(.., i)| i).collect();
    }
}
