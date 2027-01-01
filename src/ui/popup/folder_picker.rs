use std::{cmp::Ordering, sync::Arc};

use nucleo_matcher::{Utf32String, pattern::CaseMatching};

use crate::{
    domain::counts::Counts,
    domain::folder::{Folder, Role},
    domain::per_account::{AccountId, PerAccount},
    domain::shown::Shown,
    ui::popup::query_list::{Entry, QueryList},
};

#[derive(Clone, Copy)]
pub enum Purpose {
    Show,
    /// The selected Messages of this Account move to it.
    MoveTo(AccountId),
}

/// The Folder Picker: every Folder, narrowed by a typed Query with the
/// Search matcher, and the row selected; with several Accounts, a section
/// for each, headed by its address.
pub struct FolderPicker {
    purpose: Purpose,
    folders: Vec<Shown>,
    /// Each Account's address, when there are several.
    headings: Vec<Arc<str>>,
    /// Over `folders`, in the section each is listed in: All Inboxes', each
    /// Account's, then Local Drafts'; one section with one Account.
    pub list: QueryList,
}

#[derive(Clone, Copy)]
pub enum Row<'a> {
    /// The address heading an Account's section.
    Heading(&'a str),
    Folder(&'a Shown),
}

impl FolderPicker {
    /// Lists `folders`, with `shown` among them and selected; `accounts`
    /// are the addresses of this run.
    pub fn new(folders: Vec<Folder>, shown: &Shown, accounts: &PerAccount<Arc<str>>) -> Self {
        let headings = if accounts.len() > 1 {
            accounts.values().cloned().collect()
        } else {
            Vec::new()
        };

        Self::empty(Purpose::Show, headings).filled(folders, shown)
    }

    /// Lists the Folders of `account` but `shown`, to move Messages to.
    pub fn moving(folders: Vec<Folder>, shown: &Shown, account: AccountId) -> Self {
        Self::empty(Purpose::MoveTo(account), Vec::new()).filled(folders, shown)
    }

    fn empty(purpose: Purpose, headings: Vec<Arc<str>>) -> Self {
        Self {
            purpose,
            folders: Vec::new(),
            headings,
            list: QueryList::empty(CaseMatching::Smart),
        }
    }

    fn filled(mut self, folders: Vec<Folder>, shown: &Shown) -> Self {
        self.reload(folders, shown);
        self
    }

    pub const fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// Lists `folders` anew, with All Inboxes, Local Drafts, the Query and
    /// the selected Folder kept; `shown` is listed even before the Cache
    /// knows it.
    pub fn reload(&mut self, folders: Vec<Folder>, shown: &Shown) {
        let selected = self.chosen().unwrap_or(shown).clone();
        if let Purpose::MoveTo(account) = self.purpose {
            let mut folders: Vec<_> = folders
                .into_iter()
                .filter(|f| f.account == account && !shown.is(f.account, &f.name))
                .map(Shown::Folder)
                .collect();
            folders.sort_by(order);
            let sections = vec![0; folders.len()];
            self.fill(folders, sections, &selected);
            return;
        }

        let all_inboxes = (!self.headings.is_empty()).then(|| counted_all_inboxes(&folders));
        let mut folders: Vec<_> = folders.into_iter().map(Shown::Folder).collect();
        if matches!(shown, Shown::Folder(_)) && !folders.iter().any(|f| f.same(shown)) {
            folders.push(shown.clone());
        }

        folders.extend(all_inboxes);
        folders.push(Shown::LocalDrafts);
        let section = |shown: &Shown| match shown {
            Shown::AllInboxes { .. } => 0,
            Shown::LocalDrafts => self.headings.len() + 1,
            Shown::Folder(folder) => folder.account.place() + 1,
        };

        folders.sort_by(|a, b| section(a).cmp(&section(b)).then_with(|| order(a, b)));
        let sections = folders.iter().map(section).collect();
        self.fill(folders, sections, &selected);
    }

    /// Lists `folders`, sorted into their `sections`, with `selected` kept.
    fn fill(&mut self, folders: Vec<Shown>, sections: Vec<usize>, selected: &Shown) {
        let entries = folders.iter().map(haystack).zip(sections);
        let entries = entries.map(|(haystack, section)| Entry { haystack, section });
        let selected = folders.iter().position(|folder| folder.same(selected));
        self.list.list(entries.collect(), selected);
        self.folders = folders;
    }

    /// Selects `folder`; false when it is not listed.
    pub fn select(&mut self, folder: &Shown) -> bool {
        let at = self.folders.iter().position(|f| f.same(folder));
        at.is_some_and(|at| self.list.select(at))
    }

    /// The selected Folder; `None` while the Query matches none.
    pub fn chosen(&self) -> Option<&Shown> {
        self.folders.get(self.list.chosen()?)
    }

    /// The selected row, counting the headings above it.
    pub fn selected(&self) -> usize {
        let headings = self
            .heading_at()
            .take(self.list.row() + 1)
            .filter(|&heading| heading)
            .count();
        self.list.row() + headings
    }

    /// Brings the window, `fitting` rows tall, in range of the rows, with
    /// the heading right above the selected one.
    pub fn settle(&mut self, fitting: usize) {
        let (row, all) = (self.selected(), self.rows().count());
        let headed = self.heading_at().nth(self.list.row()) == Some(true);
        let first = row - usize::from(headed);
        self.list.settle(first..row + 1, all, fitting);
    }

    /// The rows shown, each section headed when there are several.
    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> + Clone {
        self.list
            .hits()
            .iter()
            .zip(self.heading_at())
            .flat_map(|(&i, heading)| {
                let heading = heading
                    .then(|| self.heading(self.list.section(i)))
                    .flatten();
                heading
                    .map(|address| Row::Heading(address))
                    .into_iter()
                    .chain([Row::Folder(&self.folders[i])])
            })
    }

    /// The address heading `section`, when it is an Account's.
    fn heading(&self, section: usize) -> Option<&Arc<str>> {
        self.headings.get(section.checked_sub(1)?)
    }

    /// For each hit, whether it opens an Account's section.
    fn heading_at(&self) -> impl Iterator<Item = bool> + Clone + '_ {
        let hits = self.list.hits();
        hits.iter().enumerate().map(move |(at, &i)| {
            let section = self.list.section(i);
            let opens = at == 0 || self.list.section(hits[at - 1]) != section;
            opens && self.heading(section).is_some()
        })
    }
}

/// All Inboxes, its counts the sum of the Inboxes' counted.
fn counted_all_inboxes(folders: &[Folder]) -> Shown {
    let inboxes = folders.iter().filter(|f| f.role == Some(Role::Inbox));
    Shown::AllInboxes {
        counts: inboxes.filter_map(|f| f.counts).reduce(Counts::plus),
    }
}

/// All Inboxes first, then the Folders in the order the Cache lists them,
/// Local Drafts right after the Drafts role.
fn order(a: &Shown, b: &Shown) -> Ordering {
    let rank = |shown: &Shown| match shown {
        Shown::AllInboxes { .. } => (false, None, false),
        Shown::Folder(folder) => (folder.role.is_none(), folder.role, false),
        Shown::LocalDrafts => (false, Some(Role::Drafts), true),
    };

    rank(a).cmp(&rank(b))
}

/// A special-use Folder answers to its label as well as to its path.
fn haystack(shown: &Shown) -> Utf32String {
    match shown.folder() {
        Some(folder) if folder.role.is_none() => Utf32String::from(&*folder.path),
        Some(folder) => Utf32String::from(format!("{}\n{}", folder.label(), folder.path)),
        None => Utf32String::from(shown.label()),
    }
}
