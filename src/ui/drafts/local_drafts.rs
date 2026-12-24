use std::{io, path::Path, time::Instant};

use crate::{
    compose::local_draft::{self, LocalDraft},
    compose::outbox::Outbox,
    ui::input::travel::Travel,
    ui::list::list_scroll::ListScroll,
};

pub struct LocalDrafts {
    rows: Vec<LocalDraft>,
    selected: usize,
    scroll: ListScroll,
    listed: Instant,
}

impl LocalDrafts {
    /// Lists the Drafts, and the Messages of `outbox`, the newest selected.
    pub fn open(outbox: &Outbox) -> io::Result<Self> {
        Ok(Self {
            rows: local_draft::list(outbox)?,
            selected: 0,
            scroll: ListScroll::default(),
            listed: Instant::now(),
        })
    }

    /// Lists them anew, the selected one kept while it is listed.
    pub fn reload(&mut self, outbox: &Outbox) -> io::Result<()> {
        // Set first, so a failing read is retried no sooner.
        self.listed = Instant::now();
        let rows = local_draft::list(outbox)?;
        let chosen = self.chosen().map(|row| row.path.clone());
        self.selected = chosen
            .and_then(|path| rows.iter().position(|row| row.path == path))
            .unwrap_or_else(|| self.selected.min(rows.len().saturating_sub(1)));
        self.rows = rows;
        Ok(())
    }

    pub fn down(&mut self) {
        self.selected = (self.selected + 1).min(self.rows.len().saturating_sub(1));
        self.scroll.follow_selection();
    }

    pub const fn up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
        self.scroll.follow_selection();
    }

    /// Selects the Draft or the Outbox Message at `path`, while it is listed.
    pub fn select(&mut self, path: &Path) {
        if let Some(row) = self.rows.iter().position(|row| row.path == path) {
            self.selected = row;
            self.scroll.follow_selection();
        }
    }

    pub const fn wheel(&mut self, travel: Travel) {
        self.scroll.wheel(travel);
    }

    pub fn chosen(&self) -> Option<&LocalDraft> {
        self.rows.get(self.selected)
    }

    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Brings the window, `fitting` rows tall, in range of the rows.
    pub fn settle(&mut self, fitting: usize) {
        let list = (self.selected, self.rows.len(), fitting);
        self.scroll.settle_lines(list);
    }

    /// The first row shown.
    pub const fn top(&self) -> usize {
        self.scroll.top()
    }

    pub const fn listed(&self) -> Instant {
        self.listed
    }

    pub fn rows(&self) -> &[LocalDraft] {
        &self.rows
    }
}
