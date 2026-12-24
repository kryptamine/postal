use std::io;

use ratatui::layout::Rect;

use crate::{
    render::body::Body,
    ui::list::inbox_view::InboxView,
    ui::outside::openers::Openers,
    ui::preview::hinted_on::HintedOn,
    ui::preview::link_hints::LinkHints,
    ui::preview::message_header,
    ui::preview::preview_pane,
    ui::preview::previews::Previews,
    ui::preview::reading::Reading,
    ui::preview::stack::{self, Shape},
    ui::state::showing::Showing,
    ui::state::toast::Toast,
};

/// The links the Preview window shows, `None` when there are none. `text`
/// is where the Preview's text goes, if it is shown.
pub fn shown_links(
    view: &InboxView,
    showing: &Showing,
    previews: &Previews,
    text: Option<Rect>,
) -> Option<LinkHints> {
    let text = text?;
    let hinted_on = HintedOn::now(view, showing);
    if let Some(reading) = showing.reading() {
        return stack_links(view, previews, reading, text, hinted_on);
    }

    let preview = previews.get(view, text.width)?;
    let header = message_header::rows(view.selected_message());
    let lines = preview_pane::body_lines(view.preview_scroll(), text, header);
    LinkHints::find([(0, &preview.body[..], lines)], hinted_on)
}

/// The links of every unfolded body of the stack that `text` shows.
fn stack_links(
    view: &InboxView,
    previews: &Previews,
    reading: &Reading,
    text: Rect,
    hinted_on: HintedOn,
) -> Option<LinkHints> {
    let window = reading.scroll..reading.scroll + usize::from(text.height);
    let bodies = stack::placed(view, previews, reading, text.width).filter_map(|placed| {
        let Shape::Unfolded(Body::Rendered(preview)) = placed.shape else {
            return None;
        };

        // Links under a pinned header cannot be seen.
        let shown = window.start + placed.pinned(window.start)..window.end;
        Some((placed.index, &preview.body[..], placed.body_lines(&shown)))
    });

    LinkHints::find(bodies, hinted_on)
}

/// Opens `url`; returns the Toast when the opener cannot start. One that
/// starts and then fails is toasted as it exits.
pub fn browse(url: &str, openers: &Openers) -> Option<Toast> {
    let exited = |outcome: io::Result<()>| outcome.err().map(|e| Toast::error(e.to_string()));
    let error = openers.open(url, exited).err()?;
    tracing::error!("opening a link failed: {error}");
    Some(Toast::error(format!("could not open the link: {error}")))
}
