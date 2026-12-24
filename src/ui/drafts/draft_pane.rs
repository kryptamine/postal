use std::borrow::Cow;

use ratatui::{buffer::Buffer, layout::Rect};

use crate::{
    compose::draft::Draft, render::labelled, render::marks::Marks, render::styled_line::StyledLine,
    render::wrap::wrap, ui::drafts::draft_preview::DraftPreview, ui::drafts::draft_rows::DraftRows,
    ui::frame::layout::text_area, ui::frame::theme::Theme, ui::frame::titled_box::titled_box,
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
        let rows = self.rows(text.width);
        let last_top = rows.count().saturating_sub(usize::from(text.height));
        let top = self.preview.scroll.min(last_top);
        for (line, row) in text.rows().zip(top..) {
            rows.draw(buf, line, row);
        }

        top
    }

    /// Its rows in a pane whose text is `width` wide.
    pub fn rows(&self, width: u16) -> DraftRows<'a> {
        let (preview, width) = (self.preview, usize::from(width));
        let mut head = Vec::new();
        let error = self.sender.as_ref().err().or(preview.failure.as_ref());
        if let Some(error) = error {
            head.extend(wrap(error, width));
            head.push(StyledLine::new());
        }

        let start = head.len();
        let (mut text, mut rendered) = (&preview.text, None);
        if let Ok(draft) = &preview.draft {
            for (label, value) in self.fields(draft) {
                let room = width.saturating_sub(label.len());
                head.extend(labelled::rows((label, Marks::LABEL), wrap(&value, room)));
            }

            (text, rendered) = (&draft.body, self.rendered);
        }

        let fields = start..head.len();
        if !fields.is_empty() {
            head.push(StyledLine::new());
        }

        DraftRows {
            theme: self.theme,
            head,
            fields,
            body: rendered.map_or_else(|| wrap(text, width).into(), Cow::Borrowed),
        }
    }

    fn fields(&self, draft: &Draft) -> Vec<(&'static str, String)> {
        let from = self.sender.clone().unwrap_or_else(|_| {
            draft
                .from
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default()
        });

        let mut fields = vec![("From    ", from), ("To      ", draft.to.to_string())];
        if draft.cc.iter().next().is_some() {
            fields.push(("Cc      ", draft.cc.to_string()));
        }

        fields.push(("Subject ", draft.subject.clone()));
        let attached = draft.attached.iter();
        fields.extend(attached.map(|attach| ("Attach  ", attach.written.clone())));
        fields
    }
}
