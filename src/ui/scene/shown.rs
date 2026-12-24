use ratatui::layout::{Position, Rect};

use crate::ui::{
    input::step::Step, preview::window::Window, scene::page::Page, scene::place::Place,
    scene::within::Within, state::toast::Toast,
};

/// A mail in its pane.
pub struct Shown<'a> {
    pub on: Within,
    pub page: Page<'a>,
    /// Where the pane's text goes.
    pub text: Rect,
    pub window: Window,
}

impl Shown<'_> {
    /// What is at `at` of the screen; `None` beside the text and on the rule
    /// under the header.
    pub fn place(&self, at: Position) -> Option<Place> {
        if !self.text.contains(at) {
            return None;
        }

        let row = self.window.row_at(usize::from(at.y - self.text.y))?;
        (row + 1 != self.window.header).then(|| Place {
            row,
            column: usize::from(at.x - self.text.x),
        })
    }

    pub fn opens(&self, at: Position) -> Option<Result<Step, Toast>> {
        self.page.opens(self.place(at)?)
    }
}
