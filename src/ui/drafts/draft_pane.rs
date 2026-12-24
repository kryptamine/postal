use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Paragraph, Widget, Wrap},
};

use crate::{
    render::styled_line::StyledLine, ui::drafts::draft_preview::DraftPreview,
    ui::frame::layout::PADDING, ui::frame::theme::Theme, ui::frame::titled_box::titled_box,
};

/// A Draft over the whole body: what went wrong first, then the headers
/// Postal parsed and the body; a Draft that does not parse shows as written.
pub struct DraftPane<'a> {
    pub theme: &'a Theme,
    pub preview: &'a DraftPreview,
    /// The `From` Postal adds, as it will read, or why the Draft has no
    /// Account to go out from.
    pub sender: Result<String, String>,
    /// The body as its HTML is laid out, in place of its text.
    pub rendered: Option<&'a [StyledLine]>,
}

/// The columns the pane over `area` writes in, inside its border.
pub const fn text_width(area: Rect) -> u16 {
    area.width.saturating_sub(2 * (1 + PADDING))
}

impl DraftPane<'_> {
    /// Draws it from its scroll position, or the last that fills the pane;
    /// returns the one drawn.
    pub fn draw(&self, area: Rect, buf: &mut Buffer) -> usize {
        let title = if self.preview.queued {
            " Outbox "
        } else {
            " Draft "
        };

        titled_box(buf, area, title, self.theme);
        let text = Rect {
            x: area.x.saturating_add(1 + PADDING),
            y: area.y.saturating_add(1),
            width: text_width(area),
            height: area.height.saturating_sub(2),
        };

        let written = Paragraph::new(self.lines()).wrap(Wrap { trim: false });
        let rows = written.line_count(text.width);
        let last_top = rows.saturating_sub(usize::from(text.height));
        let top = self.preview.scroll.min(last_top);
        let row = u16::try_from(top).unwrap_or(u16::MAX);
        written.scroll((row, 0)).render(text, buf);
        top
    }

    fn lines(&self) -> Vec<Line<'_>> {
        let preview = self.preview;
        let mut lines = Vec::new();
        let error = self.sender.as_ref().err().or(preview.failure.as_ref());
        if let Some(error) = error {
            lines.push(Line::styled(error.as_str(), self.theme.error));
        }

        if !lines.is_empty() {
            lines.push(Line::default());
        }

        let Ok(draft) = &preview.draft else {
            lines.extend(preview.text.lines().map(Line::raw));
            return lines;
        };

        let field = |label, value: String| {
            Line::from(vec![
                Span::styled(label, self.theme.field),
                Span::styled(value, Style::new()),
            ])
        };

        let from = self.sender.clone().unwrap_or_else(|_| {
            draft
                .from
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default()
        });
        lines.push(field("From    ", from));
        lines.push(field("To      ", draft.to.to_string()));
        if draft.cc.iter().next().is_some() {
            lines.push(field("Cc      ", draft.cc.to_string()));
        }

        lines.push(field("Subject ", draft.subject.clone()));
        for attach in &draft.attached {
            lines.push(field("Attach  ", attach.written.clone()));
        }

        lines.push(Line::default());
        let Some(rendered) = self.rendered else {
            lines.extend(draft.body.lines().map(Line::raw));
            return lines;
        };

        for row in rendered {
            let spans = row.segments().map(|segment| {
                let style = self.theme.painted(segment.marks, segment.paint);
                Span::styled(segment.text, style)
            });

            lines.push(Line::from(spans.collect::<Vec<_>>()));
        }

        lines
    }
}
