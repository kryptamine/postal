use std::{ops::Range, sync::Arc};

use ratatui::{buffer::Buffer, layout::Rect};

use crate::{
    account::browser, domain::message::Message, render::preview::Preview,
    render::styled_line::StyledLine, ui::frame::theme::Theme, ui::input::step::Step,
    ui::input::wanted::Purpose, ui::input::wanted::Wanted, ui::preview::message_header,
    ui::preview::preview_lines::PreviewLines, ui::scene::place::Place, ui::scene::row::Row,
    ui::state::toast::Toast,
};

/// A Message as the Preview or Reading shows it: its header, then its body.
pub struct MessagePage<'a> {
    pub theme: &'a Theme,
    pub message: &'a Message,
    /// `None` until it is rendered.
    pub body: Option<&'a Preview>,
    /// In a stack, `new` or not; `None` in the Preview.
    pub stacked: Option<bool>,
}

impl MessagePage<'_> {
    /// Its header's rows, the last of them blank or a rule.
    pub fn header(&self) -> usize {
        if self.stacked.is_some() {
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

    pub fn unit(&self, row: usize) -> Range<usize> {
        let header = self.header();
        if row < header {
            row..row + 1
        } else {
            header..self.rows()
        }
    }

    pub fn row(&self, row: usize, width: u16) -> Row<'_> {
        if let Some(line) = self.line(row) {
            return Row::Styled(line);
        }

        // The last row of the header is a rule or blank.
        if row + 1 >= self.header() {
            return Row::Plain(0..0);
        }

        let area = Rect::new(0, 0, width, 1);
        let fresh = self.stacked == Some(true);
        let value = message_header::value(area, (self.message, row), fresh);
        Row::Plain(usize::from(value.x)..usize::from(value.right()))
    }

    pub fn draw(&self, buf: &mut Buffer, area: Rect, row: usize) {
        let header = self.header();
        if row + 1 < header {
            let field = (self.message, row);
            match self.stacked {
                Some(fresh) => {
                    message_header::draw_stacked(self.theme, buf, area, field, (None, fresh));
                }
                None => message_header::draw(self.theme, buf, area, field, None),
            }
        } else if let (Some(preview), Some(index)) = (self.body, row.checked_sub(header)) {
            let lines = PreviewLines {
                theme: self.theme,
                preview,
                hints: None,
                part: 0,
            };

            lines.draw(buf, area, index);
        }
    }

    /// What a click at `at` opens, in a pane `width` wide: the link there, or
    /// the attachment; `None` on anything else.
    pub fn opens(&self, at: Place, width: u16) -> Option<Result<Step, Toast>> {
        if let Some(line) = self.line(at.row) {
            let url = line.link_at(at.column)?;
            return browser::safe(url).then(|| Ok(Step::Browse(Arc::clone(url))));
        }

        let attachments = if self.stacked.is_some() {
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
