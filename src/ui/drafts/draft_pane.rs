use std::ops::Range;

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Style,
    text::{Line, Span, Text},
    widgets::{Paragraph, Widget, Wrap},
};

use crate::{
    compose::draft::Draft, render::styled_line::StyledLine,
    ui::drafts::draft_preview::DraftPreview, ui::frame::layout::text_area, ui::frame::theme::Theme,
    ui::frame::titled_box::titled_box,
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

/// A Draft as the lines its pane wraps.
pub struct Written<'a> {
    pub lines: Vec<Line<'a>>,
    /// Which of them are the header's fields.
    pub fields: Range<usize>,
    /// The first of the body.
    pub body: usize,
    /// What the body's show, when it is laid out from its HTML.
    pub rendered: &'a [StyledLine],
}

/// `text` wrapped as the pane shows it.
pub fn wrapped<'a>(text: impl Into<Text<'a>>) -> Paragraph<'a> {
    Paragraph::new(text).wrap(Wrap { trim: false })
}

impl<'a> DraftPane<'a> {
    /// Draws it from its scroll position, or the last that fills the pane;
    /// returns the one drawn.
    pub fn draw(&self, area: Rect, buf: &mut Buffer) -> usize {
        let title = if self.preview.queued {
            " Outbox "
        } else {
            " Draft "
        };

        titled_box(buf, area, title, self.theme);
        let text = text_area(area);
        let written = wrapped(self.written().lines);
        let rows = written.line_count(text.width);
        let last_top = rows.saturating_sub(usize::from(text.height));
        let top = self.preview.scroll.min(last_top);
        let row = u16::try_from(top).unwrap_or(u16::MAX);
        written.scroll((row, 0)).render(text, buf);
        top
    }

    pub fn written(&self) -> Written<'a> {
        let preview = self.preview;
        let mut lines = Vec::new();
        let error = self.sender.as_ref().err().or(preview.failure.as_ref());
        if let Some(error) = error {
            lines.push(Line::styled(error.clone(), self.theme.error));
        }

        if !lines.is_empty() {
            lines.push(Line::default());
        }

        let start = lines.len();
        let (mut text, mut rendered) = (&preview.text, None);
        if let Ok(draft) = &preview.draft {
            lines.extend(self.fields(draft));
            (text, rendered) = (&draft.body, self.rendered);
        }

        let fields = start..lines.len();
        if !fields.is_empty() {
            lines.push(Line::default());
        }

        let body = lines.len();
        match rendered {
            Some(rows) => lines.extend(rows.iter().map(|row| self.painted(row))),
            None => lines.extend(text.lines().map(Line::raw)),
        }

        Written {
            lines,
            fields,
            body,
            rendered: rendered.unwrap_or_default(),
        }
    }

    fn fields(&self, draft: &Draft) -> Vec<Line<'a>> {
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
        let mut lines = vec![
            field("From    ", from),
            field("To      ", draft.to.to_string()),
        ];
        if draft.cc.iter().next().is_some() {
            lines.push(field("Cc      ", draft.cc.to_string()));
        }

        lines.push(field("Subject ", draft.subject.clone()));
        for attach in &draft.attached {
            lines.push(field("Attach  ", attach.written.clone()));
        }

        lines
    }

    fn painted<'r>(&self, row: &'r StyledLine) -> Line<'r> {
        let spans = row.segments().map(|segment| {
            let style = self.theme.painted(segment.marks, segment.paint);
            Span::styled(segment.text, style)
        });

        Line::from(spans.collect::<Vec<_>>())
    }
}
