use crossterm::event::KeyEvent;
use nucleo_matcher::pattern::CaseMatching;

use crate::{
    domain::label_change::LabelChange,
    domain::label_folder::LabelFolder,
    domain::message_labels::MessageLabels,
    domain::per_account::AccountId,
    ui::popup::query_list::{Entry, Pressed, QueryList},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    All,
    Some,
    None,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Listed,
    /// Ticked by its typed name, so it is listed before any server has it.
    Made,
    /// The Query names it, and no other has that name.
    Offered,
}

pub struct Row {
    pub label: LabelFolder,
    /// As the Messages had it when the popup opened.
    pub was: Tick,
    pub tick: Tick,
    pub origin: Origin,
}

/// The Labels of one Account, those its Messages have ticked, narrowed by a
/// typed Query.
pub struct LabelPicker {
    pub account: AccountId,
    /// What it acts on, with the Labels each had as it opened: the list may
    /// change under it.
    messages: Vec<MessageLabels>,
    /// Those on a Message as it opened, then the rest, each by name, then
    /// the one offered.
    rows: Vec<Row>,
    /// Over `rows`.
    pub list: QueryList,
}

impl LabelPicker {
    pub fn new(account: AccountId, messages: Vec<MessageLabels>, labels: Vec<LabelFolder>) -> Self {
        let mut picker = Self {
            account,
            messages,
            rows: Vec::new(),
            // Else `BILLS` would find no `Bills`, and not be offered either.
            list: QueryList::empty(CaseMatching::Ignore),
        };

        picker.reload(labels);
        picker
    }

    /// Lists `labels` anew, and those made here, the ticks, the Query and
    /// the selected Label kept. One made that the server now has in another
    /// case is listed as the server spells it.
    pub fn reload(&mut self, labels: Vec<LabelFolder>) {
        let selected = self.chosen().map(|row| row.label.clone());
        let before = std::mem::take(&mut self.rows);
        for label in labels {
            let was = self.had(label.name());
            let kept = before.iter().find(|row| match row.origin {
                Origin::Listed => row.label == label,
                Origin::Made => row.label.same_but_case(&label),
                Origin::Offered => false,
            });
            self.rows.push(Row {
                tick: kept.map_or(was, |row| row.tick),
                was,
                label,
                origin: Origin::Listed,
            });
        }

        for row in before.into_iter().filter(|row| row.origin == Origin::Made) {
            if !self.lists(&row.label) {
                self.rows.push(row);
            }
        }

        self.relist(selected.as_ref());
    }

    fn relist(&mut self, selected: Option<&LabelFolder>) {
        let offer = self.unlisted();
        self.rows.retain(|row| row.origin != Origin::Offered);
        self.rows
            .sort_by_cached_key(|row| (row.was == Tick::None, row.label.name().to_lowercase()));
        self.rows.extend(offer.map(|label| Row {
            label,
            was: Tick::None,
            tick: Tick::None,
            origin: Origin::Offered,
        }));
        let entries = self.rows.iter().map(|row| Entry {
            haystack: row.label.name().into(),
            section: usize::from(row.origin == Origin::Offered),
        });
        let at = selected.and_then(|label| self.position(label));
        self.list.list(entries.collect(), at);
    }

    fn unlisted(&self) -> Option<LabelFolder> {
        LabelFolder::typed(self.list.query()).filter(|typed| !self.lists(typed))
    }

    fn lists(&self, label: &LabelFolder) -> bool {
        let mut listed = self.rows.iter().filter(|r| r.origin != Origin::Offered);
        listed.any(|row| row.label.same_but_case(label))
    }

    pub fn key(&mut self, key: KeyEvent) -> Pressed {
        let pressed = self.list.key(key);
        let offered = self.rows.last().filter(|r| r.origin == Origin::Offered);
        if self.unlisted().as_ref() != offered.map(|row| &row.label) {
            self.relist(None);
        }

        pressed
    }

    fn had(&self, name: &str) -> Tick {
        let having = self.messages.iter().filter(|m| m.labels.contains(name));
        match having.count() {
            0 => Tick::None,
            n if n == self.messages.len() => Tick::All,
            _ => Tick::Some,
        }
    }

    /// False when `label` is not listed.
    pub fn select(&mut self, label: &LabelFolder) -> bool {
        let at = self.position(label);
        at.is_some_and(|at| self.list.select(at))
    }

    /// Ticks the selected Label, or takes its tick off once it is on every
    /// Message, and clears the Query for the next one.
    pub fn toggle(&mut self) {
        let Some(at) = self.list.chosen() else {
            return;
        };

        let row = &mut self.rows[at];
        row.tick = if row.tick == Tick::All {
            Tick::None
        } else {
            Tick::All
        };

        if row.origin == Origin::Offered {
            row.origin = Origin::Made;
        }

        let label = row.label.clone();
        self.list.clear_query();
        self.relist(Some(&label));
    }

    /// What the ticks changed: each Label on every Message, or off it. With
    /// none changed, the selected Label is the one meant, to put on; one
    /// offered is meant either way.
    pub fn changes(&self) -> Vec<LabelChange> {
        let mut ticked: Vec<(&Row, bool)> = self
            .rows
            .iter()
            .filter(|row| row.tick != row.was)
            .map(|row| (row, row.tick == Tick::All))
            .collect();
        let alone = ticked.is_empty();
        let chosen = self.chosen();
        let meant = chosen.filter(|row| alone || row.origin == Origin::Offered);
        ticked.extend(meant.map(|row| (row, true)));

        let each = ticked.into_iter().flat_map(|(row, added)| {
            let lacking = self
                .messages
                .iter()
                .filter(move |m| m.labels.contains(row.label.name()) != added);
            lacking.map(move |message| LabelChange {
                key: message.body_key,
                label: row.label.clone(),
                added,
            })
        });
        each.collect()
    }

    /// How many Labels `changes` puts on or takes off for their ticks; zero
    /// while the selected one alone is meant.
    pub fn ticked(&self) -> usize {
        let ticked = self.rows.iter().filter(|row| row.tick != row.was).count();
        let offered = self.chosen().is_some_and(|r| r.origin == Origin::Offered);
        if ticked == 0 {
            0
        } else {
            ticked + usize::from(offered)
        }
    }

    pub fn chosen(&self) -> Option<&Row> {
        self.rows.get(self.list.chosen()?)
    }

    pub fn settle(&mut self, fitting: usize) {
        let row = self.list.row();
        let all = self.list.hits().len();
        self.list.settle(row..row + 1, all, fitting);
    }

    pub fn rows(&self) -> impl ExactSizeIterator<Item = &Row> + Clone {
        self.list.hits().iter().map(|&i| &self.rows[i])
    }

    fn position(&self, label: &LabelFolder) -> Option<usize> {
        let at = |same: &dyn Fn(&Row) -> bool| self.rows.iter().position(same);
        at(&|row| row.label == *label).or_else(|| at(&|row| row.label.same_but_case(label)))
    }
}
