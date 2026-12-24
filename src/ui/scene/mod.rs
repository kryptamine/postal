use ratatui::layout::{Position, Rect};

use crate::{
    render::body::Body,
    ui::frame::layout::{self, Panes},
    ui::list::inbox_view::InboxView,
    ui::preview::previews::Previews,
    ui::preview::reading::Reading,
    ui::preview::stack::{self, Placed, Shape},
    ui::preview::window::Window,
    ui::scene::message_page::MessagePage,
    ui::scene::shown::Shown,
    ui::state::screen::Screen,
};

mod message_page;
mod place;
mod shown;

/// What is on the screen, to find the mail in it.
pub struct Scene<'a> {
    pub view: &'a InboxView,
    pub screen: &'a Screen,
    pub previews: &'a Previews,
    pub panes: &'a Panes,
}

impl<'a> Scene<'a> {
    /// The mail with text at `at` of the Preview or Reading.
    pub fn under(&self, at: Position) -> Option<Shown<'a>> {
        let text = layout::text_area(self.panes.preview?);
        let wanted = |shown: &Shown<'_>| shown.place(at).is_some();
        let Some(reading) = self.screen.showing.reading() else {
            return self.preview(text).filter(wanted);
        };

        stack::placed(self.view, self.previews, reading, text.width)
            .filter_map(|placed| stacked(&placed, reading, text))
            .find(wanted)
    }

    fn preview(&self, text: Rect) -> Option<Shown<'a>> {
        // The row counting Trash and Spam is no Message.
        let page = MessagePage {
            message: self.view.selected_message()?,
            body: self.previews.get(self.view, text.width),
            stacked: false,
        };

        let header = page.header();
        // A pane too short for the header shows its first rows alone.
        let (fixed, scrolled) = if usize::from(text.height) < header {
            (0, 0)
        } else {
            (header, self.view.preview_scroll())
        };

        let window = Window {
            header,
            rows: page.rows(),
            fixed,
            above: 0,
            scrolled,
        };

        Some(Shown { page, text, window })
    }
}

fn stacked<'a>(placed: &Placed<'a>, reading: &Reading, text: Rect) -> Option<Shown<'a>> {
    let Shape::Unfolded(body) = &placed.shape else {
        return None;
    };

    let page = MessagePage {
        message: placed.message,
        body: match body {
            Body::Rendered(preview) => Some(*preview),
            Body::Loading | Body::Unavailable(_) => None,
        },
        stacked: true,
    };

    let window = Window {
        // Without the row of a placeholder.
        rows: page.rows(),
        ..placed.window(reading.scroll)
    };

    Some(Shown { page, text, window })
}
