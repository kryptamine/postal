use std::sync::Arc;

use ratatui::layout::Rect;

use crate::{
    account::browser, domain::message::Message, render::preview::Preview,
    render::styled_line::StyledLine, ui::input::step::Step, ui::input::wanted::Purpose,
    ui::input::wanted::Wanted, ui::preview::message_header, ui::scene::place::Place,
    ui::state::toast::Toast,
};

/// A Message as the Preview or Reading shows it: its header, then its body.
pub struct MessagePage<'a> {
    pub message: &'a Message,
    /// `None` until it is rendered.
    pub body: Option<&'a Preview>,
    pub stacked: bool,
}

impl MessagePage<'_> {
    /// Its header's rows, the last of them blank or a rule.
    pub fn header(&self) -> usize {
        if self.stacked {
            message_header::stack_rows(self.message)
        } else {
            message_header::rows(Some(self.message))
        }
    }

    pub fn rows(&self) -> usize {
        self.header() + self.body.map_or(0, |body| body.body.len())
    }

    fn line(&self, row: usize) -> Option<&StyledLine> {
        self.body?.body.get(row.checked_sub(self.header())?)
    }

    /// What a click at `at` opens, in a pane `width` wide: the link there, or
    /// the attachment; `None` on anything else.
    pub fn opens(&self, at: Place, width: u16) -> Option<Result<Step, Toast>> {
        if let Some(line) = self.line(at.row) {
            let url = line.link_at(at.column)?;
            return browser::safe(url).then(|| Ok(Step::Browse(Arc::clone(url))));
        }

        let attachments = if self.stacked {
            message_header::STACKED_ATTACHMENTS
        } else {
            message_header::ATTACHMENTS
        };

        if at.row != attachments {
            return None;
        }

        let row = Rect::new(0, 0, width, 1);
        let column = u16::try_from(at.column).ok()?;
        let attachment = message_header::attachment_at(self.message, row, column)?;
        let wanted = Wanted::of(self.message, attachment, Purpose::Open);
        Some(wanted.map(Step::Attachment))
    }
}
