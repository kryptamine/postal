use std::fmt::Write;

use ratatui::{buffer::Buffer, layout::Rect, style::Style};

use crate::{
    render::stack_str::StackStr,
    ui::frame::theme::Theme,
    ui::popup::label_picker::{LabelPicker, Origin, Row, Tick},
};

/// Draws on `row` what each key does to the Labels as ticked now.
pub fn draw(buf: &mut Buffer, row: Rect, theme: &Theme, picker: &LabelPicker) {
    let chosen = picker.chosen();
    let mut enter = StackStr::<48>::new();
    // The texts fit, so the writes cannot fail.
    match (picker.ticked(), chosen) {
        (0, None) => {}
        (0, Some(row)) => {
            enter.write_str(alone(row)).ok();
        }
        (1, _) => {
            enter.write_str("save 1 change").ok();
        }
        (changes, _) => {
            write!(enter, "save {changes} changes").ok();
        }
    }

    let hints = [
        ("enter", enter.as_str()),
        ("tab", chosen.map_or("", tab)),
        ("esc", "cancel"),
    ];
    let mut x = row.x;
    let mut put = |text: &str, style: Style| {
        let room = usize::from(row.right().saturating_sub(x));
        x = buf.set_stringn(x, row.y, text, room, style).0;
    };

    let mut gap = "";
    for (key, does) in hints.into_iter().filter(|(_, does)| !does.is_empty()) {
        put(gap, theme.muted);
        put(key, theme.key);
        put(" ", theme.muted);
        put(does, theme.muted);
        gap = " · ";
    }
}

/// What `Enter` does with `row` selected and no tick changed.
const fn alone(row: &Row) -> &'static str {
    match (row.origin, row.tick) {
        (Origin::Offered, _) => "create and add",
        (_, Tick::All) => "close",
        (_, Tick::Some | Tick::None) => "add",
    }
}

const fn tab(row: &Row) -> &'static str {
    match (row.tick, row.was) {
        (Tick::All, Tick::All) => "remove",
        (Tick::All, Tick::Some | Tick::None) => "unselect",
        (Tick::Some | Tick::None, _) => "select",
    }
}
