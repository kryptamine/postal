use ratatui::layout::{Position, Rect};

use crate::{
    compose::accounts::Accounts,
    domain::body_key::BodyKey,
    render::body::Body,
    ui::drafts::draft_layer,
    ui::drafts::draft_pane::DraftPane,
    ui::drafts::draft_preview::DraftPreview,
    ui::frame::layout::{self, Panes},
    ui::frame::theme::Theme,
    ui::list::inbox_view::InboxView,
    ui::popup::layer::Layer,
    ui::preview::previews::Previews,
    ui::preview::reading::Reading,
    ui::preview::stack::{self, Placed, Shape},
    ui::preview::window::Window,
    ui::scene::message_page::MessagePage,
    ui::scene::page::{Kind, Page},
    ui::scene::shown::Shown,
    ui::scene::within::Within,
    ui::state::screen::Screen,
};

pub mod glyph;
mod message_page;
pub mod page;
pub mod place;
mod row;
pub mod shown;
pub mod within;

/// What is on the screen, to find the mail in it.
pub struct Scene<'a> {
    pub theme: &'a Theme,
    pub accounts: Accounts<'a>,
    pub view: &'a InboxView,
    pub screen: &'a Screen,
    pub previews: &'a Previews,
    pub panes: &'a Panes,
}

impl<'a> Scene<'a> {
    /// The mail with text at `at`.
    pub fn under(&self, at: Position) -> Option<Shown<'a>> {
        self.find(|shown| shown.place(at).is_some())
    }

    /// The folded Message at `at` in Reading, or the first of a run of them.
    pub fn folded(&self, at: Position) -> Option<BodyKey> {
        let reading = self.screen.showing.reading()?;
        let text = layout::text_area(self.panes.preview?);
        let row = usize::from(at.y.checked_sub(text.y)?);
        let open = self.screen.over.top().is_some();
        let mut stack = stack::placed(self.view, self.previews, reading, text.width);
        let placed = stack.find(|placed| placed.window(reading.scroll).row_at(row).is_some())?;
        let folded = matches!(placed.shape, Shape::Run(_) | Shape::Folded);
        (folded && !open && text.contains(at)).then_some(placed.message.body_key)
    }

    /// The mail `on`, scrolled out of the window or not; `None` once it is
    /// not what shows.
    pub fn shown(&self, on: &Within) -> Option<Shown<'a>> {
        self.find(|shown| shown.on == *on)
    }

    /// Whether the mail `on` is what shows, without laying a Draft out.
    pub fn showing(&self, on: &Within) -> bool {
        if let Some(Layer::Draft(preview)) = self.screen.over.top() {
            return *on == draft_within(preview, &self.draft_pane(preview));
        }

        self.shown(on).is_some()
    }

    fn find(&self, wanted: impl Fn(&Shown<'a>) -> bool) -> Option<Shown<'a>> {
        match self.screen.over.top() {
            Some(Layer::Draft(preview)) => return Some(self.draft(preview)).filter(wanted),
            Some(_) => return None,
            None => {}
        }

        let text = layout::text_area(self.panes.preview?);
        let Some(reading) = self.screen.showing.reading() else {
            return self.preview(text).filter(wanted);
        };

        stack::placed(self.view, self.previews, reading, text.width)
            .filter_map(|placed| self.stacked(&placed, reading, text))
            .find(wanted)
    }

    fn draft_pane(&self, preview: &'a DraftPreview) -> DraftPane<'a> {
        draft_layer::pane(preview, self.theme, self.accounts, self.panes.body)
    }

    fn draft(&self, preview: &'a DraftPreview) -> Shown<'a> {
        let text = layout::text_area(self.panes.body);
        let pane = self.draft_pane(preview);
        let draft = pane.rows(text.width);
        Shown {
            on: draft_within(preview, &pane),
            window: Window {
                header: 0,
                rows: draft.count(),
                fixed: 0,
                above: 0,
                scrolled: preview.scroll,
            },
            page: Page {
                kind: Kind::Draft(draft),
                width: text.width,
            },
            text,
        }
    }

    fn preview(&self, text: Rect) -> Option<Shown<'a>> {
        // The row counting Trash and Spam is no Message.
        let message = self.view.selected_message()?;
        let page = MessagePage {
            theme: self.theme,
            message,
            body: self.previews.get(self.view, text.width),
            stacked: None,
        };

        let header = page.header();
        // A pane too short for the header shows its first rows alone.
        let (fixed, scrolled) = if usize::from(text.height) < header {
            (0, 0)
        } else {
            (header, self.view.preview_scroll())
        };

        Some(Shown {
            on: Within::Preview(message.account, message.body_key),
            window: Window {
                header,
                rows: page.rows(),
                fixed,
                above: 0,
                scrolled,
            },
            page: Page {
                kind: Kind::Message(page),
                width: text.width,
            },
            text,
        })
    }

    fn stacked(&self, placed: &Placed<'a>, reading: &Reading, text: Rect) -> Option<Shown<'a>> {
        let Shape::Unfolded(body) = &placed.shape else {
            return None;
        };

        let message = placed.message;
        let page = MessagePage {
            theme: self.theme,
            message,
            body: match body {
                Body::Rendered(preview) => Some(*preview),
                Body::Loading | Body::Unavailable(_) => None,
            },
            stacked: Some(reading.fresh(message.body_key)),
        };

        Some(Shown {
            on: Within::Reading(message.account, message.body_key),
            window: Window {
                // Without the row of a placeholder.
                rows: page.rows(),
                ..placed.window(reading.scroll)
            },
            page: Page {
                kind: Kind::Message(page),
                width: text.width,
            },
            text,
        })
    }
}

fn draft_within(preview: &DraftPreview, pane: &DraftPane<'_>) -> Within {
    Within::Draft {
        path: preview.path.clone(),
        laid_out: pane.rendered.is_some(),
    }
}
