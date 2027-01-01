use crate::{
    domain::folder::Folder,
    domain::label_change::LabelChange,
    domain::label_folder::LabelFolder,
    domain::message_labels::MessageLabels,
    domain::per_account::AccountId,
    ui::popup::query_list::{Entry, QueryList},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    All,
    Some,
    None,
}

pub struct Row {
    pub label: LabelFolder,
    /// As the Messages had it when the popup opened.
    was: Tick,
    pub tick: Tick,
}

/// The Labels of one Account, those its Messages have ticked, narrowed by a
/// typed Query.
pub struct LabelPicker {
    pub account: AccountId,
    /// What it acts on, with the Labels each had as it opened: the list may
    /// change under it.
    messages: Vec<MessageLabels>,
    /// Those on a Message as it opened, then the rest, each by name.
    rows: Vec<Row>,
    /// Over `rows`.
    pub list: QueryList,
}

impl LabelPicker {
    pub fn new(account: AccountId, messages: Vec<MessageLabels>, folders: &[Folder]) -> Self {
        let mut picker = Self {
            account,
            messages,
            rows: Vec::new(),
            list: QueryList::empty(),
        };

        picker.reload(folders);
        picker
    }

    /// Lists the Labels among `folders` anew, the ticks, the Query and the
    /// selected Label kept.
    pub fn reload(&mut self, folders: &[Folder]) {
        let selected = self.chosen().map(|row| row.label.clone());
        let ticked = std::mem::take(&mut self.rows);
        let ours = folders.iter().filter(|f| f.account == self.account);
        let labels = ours.filter_map(|folder| LabelFolder::of(folder.name.clone()));
        self.rows = labels
            .map(|label| {
                let was = self.had(label.name());
                let kept = ticked.iter().find(|row| row.label == label);
                Row {
                    tick: kept.map_or(was, |row| row.tick),
                    was,
                    label,
                }
            })
            .collect();
        self.rows
            .sort_by_cached_key(|row| (row.was == Tick::None, row.label.name().to_lowercase()));
        let entries = self.rows.iter().map(|row| Entry {
            haystack: row.label.name().into(),
            section: 0,
        });
        let at = selected.and_then(|label| self.position(&label));
        self.list.list(entries.collect(), at);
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

        self.list.clear_query();
    }

    /// What the ticks changed: each Label on every Message, or off it. With
    /// none changed, the selected Label is the one meant, to put on.
    pub fn changes(&self) -> Vec<LabelChange> {
        let mut ticked: Vec<(&Row, bool)> = self
            .rows
            .iter()
            .filter(|row| row.tick != row.was)
            .map(|row| (row, row.tick == Tick::All))
            .collect();
        if ticked.is_empty() {
            ticked.extend(self.chosen().map(|row| (row, true)));
        }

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
        self.rows.iter().position(|row| row.label == *label)
    }
}
