use std::sync::Arc;

use ratatui::layout::{Position, Rect};

use crate::{
    account::browser,
    domain::message::Message,
    render::body::Body,
    render::preview::Preview,
    ui::input::step::Step,
    ui::input::wanted::{Purpose, Wanted},
    ui::list::inbox_view::InboxView,
    ui::preview::message_header,
    ui::preview::previews::Previews,
    ui::preview::reading::Reading,
    ui::preview::stack::{self, Shape},
    ui::state::showing::Showing,
    ui::state::toast::Toast,
};

/// What a row of the Preview or Reading shows of a Message.
enum Row<'a> {
    Attachments(&'a Message),
    Line(&'a Preview, usize),
}

/// What a click at `at` opens in the Preview or Reading, whose text goes in
/// `text`: the link there, or the attachment; `None` on anything else.
pub fn clicked(
    view: &InboxView,
    showing: &Showing,
    previews: &Previews,
    text: Rect,
    at: Position,
) -> Option<Result<Step, Toast>> {
    if !text.contains(at) {
        return None;
    }

    let row = usize::from(at.y - text.y);
    let shown = showing.reading().map_or_else(
        || in_preview(view, previews, text, row),
        |reading| in_stack(view, previews, reading, text, row),
    )?;

    match shown {
        Row::Attachments(message) => {
            let line = Rect::new(text.x, at.y, text.width, 1);
            let attachment = message_header::attachment_at(message, line, at.x)?;
            let wanted = Wanted::of(message, attachment, Purpose::Open);
            Some(wanted.map(Step::Attachment))
        }
        Row::Line(preview, line) => {
            let column = usize::from(at.x - text.x);
            let url = preview.body.get(line)?.link_at(column)?;
            browser::safe(url).then(|| Ok(Step::Browse(Arc::clone(url))))
        }
    }
}

fn in_preview<'a>(
    view: &'a InboxView,
    previews: &'a Previews,
    text: Rect,
    row: usize,
) -> Option<Row<'a>> {
    let message = view.selected_message()?;
    let Some(line) = row.checked_sub(message_header::rows(Some(message))) else {
        return (row == message_header::ATTACHMENTS).then_some(Row::Attachments(message));
    };

    let preview = previews.get(view, text.width)?;
    Some(Row::Line(preview, view.preview_scroll() + line))
}

fn in_stack<'a>(
    view: &'a InboxView,
    previews: &'a Previews,
    reading: &'a Reading,
    text: Rect,
    row: usize,
) -> Option<Row<'a>> {
    let window = reading.scroll..reading.scroll + usize::from(text.height);
    let (placed, row) = stack::placed(view, previews, reading, text.width)
        .find_map(|placed| placed.row_at(&window, row).map(|row| (placed, row)))?;
    let Shape::Unfolded(body) = placed.shape else {
        return None;
    };

    let header = message_header::stack_rows(placed.message);
    match (row.checked_sub(header), body) {
        (Some(line), Body::Rendered(preview)) => Some(Row::Line(preview, line)),
        (Some(_), Body::Loading | Body::Unavailable(_)) => None,
        (None, _) => {
            (row == message_header::STACKED_ATTACHMENTS).then_some(Row::Attachments(placed.message))
        }
    }
}
