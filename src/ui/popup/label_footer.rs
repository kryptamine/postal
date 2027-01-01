use std::fmt::Write;

use ratatui::{buffer::Buffer, layout::Rect};

use crate::{
    render::stack_str::StackStr,
    ui::frame::theme::Theme,
    ui::popup::key_row,
    ui::popup::label_picker::{LabelPicker, Origin, Row, Tick},
};

/// Draws on `row` what each key does to the Labels as ticked now.
pub fn draw(buf: &mut Buffer, row: Rect, theme: &Theme, picker: &LabelPicker) {
    let chosen = picker.chosen();
    let mut save = StackStr::<48>::new();
    // The texts fit, so the writes cannot fail.
    match picker.ticked() {
        0 => {}
        1 => {
            save.write_str("save 1 change").ok();
        }
        changes => {
            write!(save, "save {changes} changes").ok();
        }
    }

    let save = Some(save.as_str()).filter(|save| !save.is_empty());

    let keys = [
        ("enter", save.or_else(|| chosen.map(alone))),
        ("tab", chosen.map(tab)),
        ("esc", Some("cancel")),
    ];
    key_row::draw(buf, row, theme, &keys);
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
