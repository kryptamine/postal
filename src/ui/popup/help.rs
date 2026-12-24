use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Position, Rect};

use crate::ui::input::{
    field::{self, Stroke},
    travel::Travel,
};

#[derive(Default)]
pub struct Help {
    /// What the rows are narrowed to; empty for all of them.
    pub query: String,
    /// The filter is being typed: keys go into `query`.
    pub filtering: bool,
    /// The first row of the body shown.
    pub scroll: usize,
    /// The furthest `scroll` goes, and the body's height, as last drawn.
    pub bottom: usize,
    pub height: usize,
    /// The popup, as last drawn.
    pub area: Rect,
    /// After the filter while it is typed, as last drawn.
    pub cursor: Option<Position>,
}

impl Help {
    /// Takes one pressed key; false when it closes the popup.
    pub fn key(&mut self, key: KeyEvent) -> bool {
        if self.filtering && self.filter(key) {
            return true;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') => self.by(self.half()),
                KeyCode::Char('u') => self.by(-self.half()),
                KeyCode::Char('j') => self.by(1),
                KeyCode::Char('k') => self.by(-1),
                _ => {}
            }

            return true;
        }

        match key.code {
            KeyCode::Down | KeyCode::Char('j') => self.by(1),
            KeyCode::Up | KeyCode::Char('k') => self.by(-1),
            KeyCode::PageDown => self.by(self.half()),
            KeyCode::PageUp => self.by(-self.half()),
            KeyCode::Char('g') | KeyCode::Home => self.scroll = 0,
            KeyCode::Char('G') | KeyCode::End => self.scroll = self.bottom,
            KeyCode::Char('/') => {
                self.filtering = true;
                self.scroll = 0;
            }
            KeyCode::Char('?' | 'q') | KeyCode::Esc | KeyCode::Enter => return false,
            _ => {}
        }

        true
    }

    /// A key while the filter is typed; false for one it leaves to scroll.
    fn filter(&mut self, key: KeyEvent) -> bool {
        match field::stroke(key) {
            Some(Stroke::Change(change)) => {
                change.apply(&mut self.query);
            }
            Some(Stroke::Submit) => self.filtering = false,
            Some(Stroke::Back) => {
                self.query.clear();
                self.filtering = false;
            }
            Some(Stroke::Cancel) | None => return false,
        }

        self.scroll = 0;
        true
    }

    pub fn scroll(&mut self, travel: Travel) {
        self.scroll = travel.from(self.scroll).min(self.bottom);
    }

    fn half(&self) -> isize {
        isize::try_from(self.height / 2)
            .unwrap_or(isize::MAX)
            .max(1)
    }

    fn by(&mut self, rows: isize) {
        self.scroll = self.scroll.saturating_add_signed(rows).min(self.bottom);
    }
}
