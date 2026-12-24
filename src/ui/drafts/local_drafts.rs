use std::{io, path::Path, time::Instant};

use crate::{
    compose::local_draft::{self, LocalDraft},
    compose::outbox::Outbox,
    ui::input::travel::Travel,
    ui::list::selection::Selection,
};

pub struct LocalDrafts {
    rows: Vec<LocalDraft>,
    selection: Selection,
    listed: Instant,
}

impl LocalDrafts {
    /// Lists the Drafts, and the Messages of `outbox`, the newest selected.
    pub fn open(outbox: &Outbox) -> io::Result<Self> {
        Ok(Self {
            rows: local_draft::list(outbox)?,
            selection: Selection::default(),
            listed: Instant::now(),
        })
    }

    /// Lists them anew, the selected one kept while it is listed.
    pub fn reload(&mut self, outbox: &Outbox) -> io::Result<()> {
        // Set first, so a failing read is retried no sooner.
        self.listed = Instant::now();
        let rows = local_draft::list(outbox)?;
        let chosen = self.chosen().map(|row| row.path.clone());
        let row = chosen
            .and_then(|path| rows.iter().position(|row| row.path == path))
            .unwrap_or_else(|| self.selection.row().min(rows.len().saturating_sub(1)));
        self.selection.moved(row);
        self.rows = rows;
        Ok(())
    }

    pub fn down(&mut self) {
        let last = self.rows.len().saturating_sub(1);
        self.selection.go_to((self.selection.row() + 1).min(last));
    }

    pub const fn up(&mut self) {
        self.selection.go_to(self.selection.row().saturating_sub(1));
    }

    /// Selects the Draft or the Outbox Message at `path`, while it is listed.
    pub fn select(&mut self, path: &Path) {
        if let Some(row) = self.rows.iter().position(|row| row.path == path) {
            self.selection.go_to(row);
        }
    }

    pub const fn wheel(&mut self, travel: Travel) {
        self.selection.wheel(travel);
    }

    pub fn chosen(&self) -> Option<&LocalDraft> {
        self.rows.get(self.selection.row())
    }

    pub const fn selected(&self) -> usize {
        self.selection.row()
    }

    /// Brings the window, `fitting` rows tall, in range of the rows.
    pub fn settle(&mut self, fitting: usize) {
        let row = self.selection.row();
        self.selection
            .settle(row..row + 1, self.rows.len(), fitting);
    }

    /// The first row shown.
    pub const fn top(&self) -> usize {
        self.selection.top()
    }

    pub const fn listed(&self) -> Instant {
        self.listed
    }

    pub fn rows(&self) -> &[LocalDraft] {
        &self.rows
    }
}
