use std::time::Duration;

use ratatui::layout::Position;
use tokio::time::Instant;

use crate::{
    ui::error::Error,
    ui::highlight::{Highlight, passage, start::Start},
    ui::input::travel::Travel,
    ui::react::copying::copy,
    ui::run::Model,
    ui::scene::within::Within,
};

/// Between two rows a drag held past the edge scrolls.
const SCROLL_EVERY: Duration = Duration::from_millis(50);

/// The left button held down since it pressed on a mail, and moved.
pub struct Dragging {
    on: Within,
    from: Start,
    pointer: Position,
    /// When the mail next scrolls, while the pointer is past its edge.
    scrolls: Option<Instant>,
}

impl Dragging {
    pub fn new((on, from): (Within, Start), pointer: Position) -> Self {
        Self {
            on,
            from,
            pointer,
            scrolls: None,
        }
    }

    pub const fn due(&self) -> Option<Instant> {
        self.scrolls
    }

    /// Looks `now` at what is under the pointer, once the scroll that moved
    /// it is drawn: only the draw keeps the scroll in range.
    pub fn scrolled(self, now: Instant) -> Self {
        Self {
            scrolls: Some(now),
            ..self
        }
    }

    /// Highlights up to `pointer`; `None` once the mail is gone.
    pub fn to(
        mut self,
        model: &mut Model,
        pointer: Position,
        now: Instant,
    ) -> Result<Option<Self>, Error> {
        self.pointer = pointer;
        let panes = model.panes()?;
        let Some(shown) = model.scene(&panes).shown(&self.on) else {
            return Ok(None);
        };

        let past = self.from.overrun(&shown, pointer).is_some();
        let to = self.from.reach(&shown, pointer);
        self.scrolls = past.then(|| self.scrolls.unwrap_or(now));
        model.ui.screen.highlight =
            Some(Highlight::between(self.on.clone(), (self.from.place, to)));
        Ok(Some(self))
    }

    /// Scrolls a row when that is due `now`.
    pub fn tick(mut self, model: &mut Model, now: Instant) -> Result<Option<Self>, Error> {
        if self.scrolls.is_none_or(|due| now < due) {
            return Ok(Some(self));
        }

        let panes = model.panes()?;
        let shown = model.scene(&panes).shown(&self.on);
        if let Some(direction) = shown.and_then(|shown| self.from.overrun(&shown, self.pointer)) {
            model.ui.scroll_mail(Travel { direction, rows: 1 });
        }

        self.scrolls = Some(now + SCROLL_EVERY);
        let pointer = self.pointer;
        self.to(model, pointer, now)
    }

    pub fn release(self, model: &mut Model, at: Position, now: Instant) -> Result<(), Error> {
        self.to(model, at, now)?;
        let Some(highlight) = &model.ui.screen.highlight else {
            return Ok(());
        };

        let panes = model.panes()?;
        let shown = model.scene(&panes).shown(&highlight.on);
        let text = shown.map(|shown| passage::between(&shown.page, highlight.ends()).text);
        copy(model, &text.unwrap_or_default())
    }
}
