use crossterm::event::{MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use tokio::time::Instant;

use crate::{
    ui::error::Error, ui::frame::draw, ui::input::keymap::Direction, ui::input::travel::Travel,
    ui::run::Model, ui::state::ui::Ui,
};

/// Rows of a mail one notch of the wheel scrolls.
const NOTCH: usize = 3;

/// What is at a place on the screen, whatever covers it left out.
enum Under {
    /// The layer taking the keys.
    Layer,
    List,
    /// The Preview or Reading.
    Mail,
}

/// Does what the mouse asks `now`: the wheel scrolls what is under it.
pub fn act(model: &mut Model, event: MouseEvent, now: Instant) -> Result<(), Error> {
    let at = Position::new(event.column, event.row);
    model.away.key(now);
    match event.kind {
        MouseEventKind::ScrollDown => wheel(model, Direction::Down, at),
        MouseEventKind::ScrollUp => wheel(model, Direction::Up, at),
        _ => Ok(()),
    }
}

fn wheel(model: &mut Model, direction: Direction, at: Position) -> Result<(), Error> {
    model.ui.screen.over.cancel_hints();
    let under = under(model, at)?;
    let Ui { view, screen } = &mut model.ui;
    let travel = Travel {
        direction,
        rows: NOTCH,
    };

    match (under, screen.showing.reading_mut()) {
        (None, _) => {}
        (Some(Under::Layer), _) => {
            if let Some(layer) = screen.over.top_mut() {
                layer.scroll(travel);
            }
        }
        (Some(Under::List), _) => view.wheel(direction),
        (Some(Under::Mail), Some(reading)) => reading.scroll(travel),
        (Some(Under::Mail), None) => view.scroll(travel),
    }

    Ok(())
}

/// What is at `at`; `None` under the `?` popup and the Search's suggestions,
/// which have no use for the mouse, and outside the panes.
fn under(model: &Model, at: Position) -> Result<Option<Under>, Error> {
    let Ui { view, screen } = &model.ui;
    let panes = model.tty.panes(screen.showing.mode())?;
    if screen.help.is_some() {
        return Ok(None);
    }

    if screen.over.top().is_some() {
        return Ok(panes.body.contains(at).then_some(Under::Layer));
    }

    let menu = draw::menu(model.theme, view, screen.keys(), panes.hint)
        .and_then(|menu| menu.place(panes.body.union(panes.hint)));
    if menu.is_some_and(|menu| menu.contains(at)) {
        return Ok(None);
    }

    if panes.list.is_some_and(|list| list.contains(at)) {
        return Ok(Some(Under::List));
    }

    let mail = panes.preview.is_some_and(|pane| pane.contains(at));
    Ok(mail.then_some(Under::Mail))
}
