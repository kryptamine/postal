use std::borrow::Cow;

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    style::Style,
    widgets::StatefulWidget,
};

use crate::{
    ui::frame::theme::Theme,
    ui::popup::hit::Hit,
    ui::popup::label_footer,
    ui::popup::label_picker::{LabelPicker, Origin, Row, Tick},
    ui::popup::query_box::{self, QueryBox, Shape},
    ui::widgets::{centred::centred, truncate},
};

const TITLE: &str = " Labels ";
/// Wide enough for the longest footer; its rows are a blank one and the keys.
const SHAPE: Shape = Shape {
    width: 54,
    footer: 2,
};
/// The columns of a row's tick and of its dot, each with the gap after it.
const TICK: u16 = 4;
const DOT: u16 = 2;

/// The Labels centred over `area`: the Query, a rule, then a row per Label,
/// its tick and a dot of its colour before its name in full, and the keys.
/// Its state is where the terminal's cursor goes.
pub struct LabelPopup<'a> {
    pub theme: &'a Theme,
    pub picker: &'a LabelPicker,
}

impl StatefulWidget for LabelPopup<'_> {
    type State = Option<Position>;

    fn render(self, area: Rect, buf: &mut Buffer, cursor: &mut Option<Position>) {
        let popup = popup(area, self.picker);
        let shared = QueryBox {
            theme: self.theme,
            popup,
            shape: SHAPE,
        };

        *cursor = shared.draw(buf, TITLE, self.picker.list.query());
        if let Some(row) = query_box::footer(popup, SHAPE) {
            label_footer::draw(buf, row, self.theme, self.picker);
        }

        if self.picker.rows().len() == 0 {
            let none = if self.picker.list.query().is_empty() {
                "no Labels"
            } else {
                "no matches"
            };

            return centred(none, query_box::list(popup, SHAPE), buf);
        }

        let at = (self.picker.list.top(), self.picker.list.row());
        let rows = self.picker.rows();
        shared.draw_rows(buf, at, rows, |buf, place, style, row| {
            self.label(buf, place, style, row);
        });
    }
}

impl LabelPopup<'_> {
    fn label(&self, buf: &mut Buffer, place: Rect, style: Style, row: &Row) {
        let offered = row.origin == Origin::Offered;
        let (mark, look) = match row.tick {
            Tick::All => ("[x]", self.theme.key),
            Tick::Some => ("[-]", self.theme.key),
            Tick::None if offered => (" + ", self.theme.key),
            Tick::None => ("[ ]", self.theme.muted),
        };

        // The selected row keeps to its own colours.
        let tone = |own: Style| if style == Style::new() { own } else { style };
        let label = row.label.name();
        let hue = self.theme.chip((self.picker.account, label), false).fg;
        let ink = hue.map_or_else(Style::new, |fg| Style::new().fg(fg));
        let room = usize::from(place.width);
        buf.set_stringn(place.x, place.y, mark, room, tone(look));
        let (x, room) = (place.x + TICK, room.saturating_sub(usize::from(TICK)));
        buf.set_stringn(x, place.y, "●", room, tone(ink));
        let name = Rect {
            x: x + DOT,
            width: place.width.saturating_sub(TICK + DOT),
            ..place
        };

        let text = if offered {
            Cow::Owned(format!("Create \"{label}\""))
        } else {
            Cow::Borrowed(label)
        };

        truncate::draw(buf, name, &text, style);
    }
}

pub fn popup(area: Rect, picker: &LabelPicker) -> Rect {
    query_box::popup(area, SHAPE, picker.rows().len())
}

pub fn fitting(area: Rect, picker: &LabelPicker) -> usize {
    query_box::fitting(area, SHAPE, picker.rows().len())
}

pub fn hit(area: Rect, picker: &LabelPicker, at: Position) -> Option<Hit> {
    let rows = (picker.list.top(), picker.rows().len());
    let row = picker
        .rows()
        .nth(query_box::row_at(area, SHAPE, rows, at)?)?;
    Some(Hit::Label(row.label.clone()))
}
