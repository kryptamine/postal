use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::{Position, Rect};
use tokio::time::Instant;

use crate::{
    ui::drafts::local_drafts_layer,
    ui::error::Error,
    ui::exit::Exit,
    ui::frame::draw,
    ui::highlight::{Highlight, paragraph, start::Start, word},
    ui::input::keymap::Direction,
    ui::input::travel::Travel,
    ui::list::message_list,
    ui::popup::hit::Hit,
    ui::popup::layer::Layer,
    ui::react::click::{Click, Row, Took},
    ui::react::copying::copy,
    ui::react::dragging::Dragging,
    ui::run::Model,
    ui::scene::within::Within,
    ui::state::ui::Ui,
};

/// Rows of a mail one notch of the wheel scrolls.
const NOTCH: usize = 3;

pub enum Pressed {
    /// Where it was pressed still, for its release there to act.
    Still(Press),
    Dragging(Dragging),
}

pub struct Press {
    at: Position,
    when: Instant,
    does: Option<Click>,
    /// The text there, which a drag highlights from.
    text: Option<(Within, Start)>,
}

impl Press {
    const fn on(click: Click, (at, when): (Position, Instant)) -> Self {
        Self {
            at,
            when,
            does: Some(click),
            text: None,
        }
    }
}

impl Pressed {
    /// When a drag next scrolls the mail.
    pub const fn due(&self) -> Option<Instant> {
        match self {
            Self::Still(_) => None,
            Self::Dragging(dragging) => dragging.due(),
        }
    }
}

/// What is at a place on the screen, whatever covers it left out.
enum Under {
    /// The `?` popup or beside it.
    Help,
    /// The layer taking the keys.
    Layer,
    /// The Message List, in this pane.
    List(Rect),
    Mail,
}

/// Does what the mouse asks `now`: the wheel scrolls what is under it, a
/// click, a release where the press was, acts on it, and a drag, a double or a
/// triple click highlights the text of a mail.
pub fn act(model: &mut Model, event: MouseEvent, now: Instant) -> Result<Option<Exit>, Error> {
    let at = Position::new(event.column, event.row);
    let pressed = model.pointer.pressed.take();
    model.away.key(now);
    match (event.kind, pressed) {
        (MouseEventKind::ScrollDown, pressed) => wheel(model, Direction::Down, (at, now), pressed)?,
        (MouseEventKind::ScrollUp, pressed) => wheel(model, Direction::Up, (at, now), pressed)?,
        (MouseEventKind::Down(button), _) => {
            model.ui.screen.highlight = None;
            if button == MouseButton::Left && event.modifiers.is_empty() {
                model.pointer.pressed = press(model, at, now)?.map(Pressed::Still);
            }
        }
        (MouseEventKind::Drag(MouseButton::Left), Some(pressed)) => {
            model.pointer.pressed = drag(model, pressed, at, now)?;
        }
        (MouseEventKind::Up(MouseButton::Left), Some(Pressed::Dragging(dragging))) => {
            dragging.release(model, at, now)?;
        }
        (MouseEventKind::Up(MouseButton::Left), Some(Pressed::Still(press))) if press.at == at => {
            return click(model, press);
        }
        _ => {}
    }

    Ok(None)
}

/// Scrolls the mail under a drag held past its edge, when that is due `now`.
pub fn tick(model: &mut Model, now: Instant) -> Result<(), Error> {
    model.pointer.pressed = match model.pointer.pressed.take() {
        Some(Pressed::Dragging(dragging)) => dragging.tick(model, now)?.map(Pressed::Dragging),
        pressed => pressed,
    };

    Ok(())
}

fn click(model: &mut Model, press: Press) -> Result<Option<Exit>, Error> {
    if model.away.focusing(press.when) {
        return Ok(None);
    }

    press.does.map_or(Ok(None), |click| click.act(model))
}

/// The button pressed at `at`; `None` where that did all there is to do, as
/// the second press of a double click does.
fn press(model: &mut Model, at: Position, now: Instant) -> Result<Option<Press>, Error> {
    if model.ui.screen.over.hinting() {
        model.pointer.clicks.forget();
        return Ok(Some(Press::on(Click::EndHints, (at, now))));
    }

    let count = model.pointer.clicks.press(at, now);
    if count == 1 {
        model.pointer.took = None;
    }

    let again = match &model.pointer.took {
        Some(Took::Done) => return Ok(None),
        Some(Took::Selected(row)) => Some(Click::Enter(row.clone())),
        None => None,
    };

    let under = under(model, at)?;
    let click = match again {
        Some(again) => Some(again),
        None => click_on(model, under.as_ref(), at)?,
    };

    if let Some(click) = click {
        return Ok(Some(Press::on(click, (at, now))));
    }

    if !matches!(under, Some(Under::Mail | Under::Layer)) {
        return Ok(None);
    }

    if count > 1 {
        highlight_around(model, at, count)?;
        return Ok(None);
    }

    let panes = model.panes()?;
    let shown = model.scene(&panes).under(at);
    let opens = shown.as_ref().and_then(|shown| shown.opens(at));
    let text = shown.and_then(|shown| {
        let start = Start::on(&shown, shown.place(at)?);
        Some((shown.on, start))
    });

    Ok(Some(Press {
        at,
        when: now,
        does: opens.map(|opens| opens.map_or_else(Click::Refuse, Click::Open)),
        text,
    }))
}

/// What a click at `at` does to what is there but the text of a mail.
fn click_on(model: &Model, under: Option<&Under>, at: Position) -> Result<Option<Click>, Error> {
    let Ui { view, screen } = &model.ui;
    let panes = model.panes()?;
    Ok(match (under, screen.over.top()) {
        (Some(Under::Help), _) => {
            let help = screen.help.as_ref();
            help.filter(|help| !help.area.contains(at))
                .map(|_| Click::CloseHelp)
        }
        (Some(Under::List(list)), _) => message_list::row_at(view, *list, at)
            .and_then(|row| Row::listed(view, row))
            .map(Click::Select),
        (Some(Under::Layer), Some(Layer::LocalDrafts(local))) => {
            local_drafts_layer::under(local, panes.body, at)
                .map(|row| Click::Select(Row::Draft(row.path.clone())))
        }
        (Some(Under::Layer), Some(layer)) => layer.hit(panes.body, at).map(Click::Popup),
        (Some(Under::Mail), _) => model.scene(&panes).folded(at).map(Click::Unfold),
        _ => None,
    })
}

/// Highlights and copies the word at `at` on the second click there, the
/// paragraph on the third.
fn highlight_around(model: &mut Model, at: Position, count: u8) -> Result<(), Error> {
    let panes = model.panes()?;
    let found = model.scene(&panes).under(at).and_then(|shown| {
        let place = shown.place(at)?;
        let passage = if count == 2 {
            word::at(&shown.page, place)
        } else {
            paragraph::at(&shown.page, place.row)
        };

        Some((shown.on, passage?))
    });

    let Some((on, passage)) = found else {
        return Ok(());
    };

    let ends = (passage.start, passage.end);
    model.ui.screen.highlight = Some(Highlight::between(on, ends));
    copy(model, &passage.text)
}

fn drag(
    model: &mut Model,
    pressed: Pressed,
    at: Position,
    now: Instant,
) -> Result<Option<Pressed>, Error> {
    let dragging = match pressed {
        // Some terminals report a drag before the pointer leaves its cell.
        Pressed::Still(press) if press.at == at => return Ok(Some(Pressed::Still(press))),
        Pressed::Still(press) => {
            model.pointer.clicks.forget();
            press.text.map(|text| Dragging::new(text, at))
        }
        Pressed::Dragging(dragging) => Some(dragging),
    };

    let dragging = dragging.map_or(Ok(None), |dragging| dragging.to(model, at, now))?;
    Ok(dragging.map(Pressed::Dragging))
}

fn wheel(
    model: &mut Model,
    direction: Direction,
    (at, now): (Position, Instant),
    pressed: Option<Pressed>,
) -> Result<(), Error> {
    model.ui.screen.over.cancel_hints();
    model.pointer.clicks.forget();
    let travel = Travel {
        direction,
        rows: NOTCH,
    };

    match under(model, at)? {
        None => {}
        Some(Under::List(_)) => model.ui.view.wheel(direction),
        Some(Under::Help) => {
            let help = model.ui.screen.help.as_mut();
            if let Some(help) = help.filter(|help| help.area.contains(at)) {
                help.scroll(travel);
            }
        }
        Some(Under::Layer) => {
            let body = model.panes()?.body;
            let hit = model.ui.screen.over.top().and_then(|top| top.hit(body, at));
            if body.contains(at) && !matches!(hit, Some(Hit::Outside)) {
                model.ui.scroll(travel);
            }
        }
        Some(Under::Mail) => model.ui.scroll(travel),
    }

    // A drag goes on over the rows scrolled under it; a click does not.
    if let Some(Pressed::Dragging(dragging)) = pressed {
        model.pointer.pressed = Some(Pressed::Dragging(dragging.scrolled(now)));
    }

    Ok(())
}

/// What is at `at`: whatever is open over the panes, wherever on the screen,
/// else a pane; `None` on the Search's suggestions and the hint line.
fn under(model: &Model, at: Position) -> Result<Option<Under>, Error> {
    let Ui { view, screen } = &model.ui;
    let panes = model.panes()?;
    if screen.help.is_some() {
        return Ok(Some(Under::Help));
    }

    if screen.over.top().is_some() {
        return Ok(Some(Under::Layer));
    }

    let menu = draw::menu(model.theme, view, screen.keys(), panes.hint)
        .and_then(|menu| menu.place(panes.body.union(panes.hint)));
    if menu.is_some_and(|menu| menu.contains(at)) {
        return Ok(None);
    }

    if let Some(list) = panes.list.filter(|list| list.contains(at)) {
        return Ok(Some(Under::List(list)));
    }

    let mail = panes.preview.filter(|pane| pane.contains(at));
    Ok(mail.map(|_| Under::Mail))
}
