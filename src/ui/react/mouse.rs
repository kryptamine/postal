use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use tokio::time::Instant;

use crate::{
    ui::error::Error, ui::exit::Exit, ui::frame::draw, ui::input::keymap::Direction,
    ui::input::step::Step, ui::input::travel::Travel, ui::react::take::take, ui::run::Model,
    ui::state::toast::Toast, ui::state::ui::Ui,
};

/// Rows of a mail one notch of the wheel scrolls.
const NOTCH: usize = 3;

/// The left button held down, for its release at the same cell to act.
pub struct Pressed {
    at: Position,
    when: Instant,
    does: Click,
}

/// What a click does, as of the press: mail that comes in before the
/// release may move something else under it.
enum Click {
    EndHints,
    Open(Step),
    Refuse(Toast),
}

/// What is at a place on the screen, whatever covers it left out.
enum Under {
    /// The layer taking the keys.
    Layer,
    List,
    /// The Preview or Reading.
    Mail,
}

/// Does what the mouse asks `now`: the wheel scrolls what is under it, and
/// a click, a release where the press was, opens it.
pub fn act(model: &mut Model, event: MouseEvent, now: Instant) -> Result<Option<Exit>, Error> {
    let at = Position::new(event.column, event.row);
    let pressed = model.pressed.take();
    model.away.key(now);
    match event.kind {
        MouseEventKind::ScrollDown => wheel(model, Direction::Down, at)?,
        MouseEventKind::ScrollUp => wheel(model, Direction::Up, at)?,
        MouseEventKind::Down(MouseButton::Left) if event.modifiers.is_empty() => {
            let does = press(model, at)?;
            model.pressed = does.map(|does| Pressed {
                at,
                when: now,
                does,
            });
        }
        MouseEventKind::Up(MouseButton::Left) => {
            if let Some(pressed) = pressed.filter(|pressed| pressed.at == at) {
                return click(model, pressed);
            }
        }
        _ => {}
    }

    Ok(None)
}

fn click(model: &mut Model, pressed: Pressed) -> Result<Option<Exit>, Error> {
    if model.away.focusing(pressed.when) {
        return Ok(None);
    }

    let screen = &mut model.ui.screen;
    match pressed.does {
        Click::EndHints => screen.over.cancel_hints(),
        Click::Refuse(toast) => screen.toast = Some(toast),
        Click::Open(step) => return take(model, step, None),
    }

    Ok(None)
}

fn press(model: &Model, at: Position) -> Result<Option<Click>, Error> {
    if model.ui.screen.over.hinting() {
        return Ok(Some(Click::EndHints));
    }

    if !matches!(under(model, at)?, Some(Under::Mail)) {
        return Ok(None);
    }

    let panes = model.panes()?;
    let opens = model
        .scene(&panes)
        .under(at)
        .and_then(|shown| shown.opens(at));
    Ok(opens.map(|opens| opens.map_or_else(Click::Refuse, Click::Open)))
}

fn wheel(model: &mut Model, direction: Direction, at: Position) -> Result<(), Error> {
    model.ui.screen.over.cancel_hints();
    let travel = Travel {
        direction,
        rows: NOTCH,
    };

    match under(model, at)? {
        None => {}
        Some(Under::List) => model.ui.view.wheel(direction),
        Some(Under::Layer | Under::Mail) => model.ui.scroll_mail(travel),
    }

    Ok(())
}

/// What is at `at`; `None` under the `?` popup and the Search's suggestions,
/// which have no use for the mouse, and outside the panes.
fn under(model: &Model, at: Position) -> Result<Option<Under>, Error> {
    let Ui { view, screen } = &model.ui;
    let panes = model.panes()?;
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

    let mail = panes.preview.filter(|pane| pane.contains(at));
    Ok(mail.map(|_| Under::Mail))
}
