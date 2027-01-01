use crossterm::event::KeyEvent;
use ratatui::{Frame, layout::Rect};

use crate::{
    ui::frame::theme::Theme,
    ui::input::keymap::{Hint, Key},
    ui::input::step::{Steer, Step},
    ui::popup::hit::Hit,
    ui::popup::label_picker::LabelPicker,
    ui::popup::label_popup::{self, LabelPopup},
    ui::popup::layer_act::Act,
    ui::popup::query_box,
    ui::popup::query_list::{Pressed, SELECT},
};

pub const HINTS: &[Hint] = &[
    SELECT,
    Hint {
        keys: "tab",
        description: "tick",
    },
    Hint {
        keys: "enter",
        description: "apply",
    },
    Hint {
        keys: "esc",
        description: "cancel",
    },
];

pub fn key(picker: &mut LabelPicker, key: KeyEvent) -> Act {
    if Key::Tab.matches(key) {
        picker.toggle();
        return Act::Stay;
    }

    match picker.list.key(key) {
        Pressed::Enter => apply(picker),
        Pressed::Done(act) => act,
    }
}

fn apply(picker: &LabelPicker) -> Act {
    let changes = picker.changes();
    if !changes.is_empty() {
        return Act::Close(Step::Steer(Steer::Label(picker.account, changes)));
    }

    // On every Message already; with no match there is nothing to apply.
    if picker.chosen().is_some() {
        Act::Close(Step::Stay)
    } else {
        Act::Stay
    }
}

pub fn click(picker: &mut LabelPicker, hit: &Hit) -> Act {
    if let Hit::Label(folder) = hit
        && picker.select(folder)
    {
        picker.toggle();
    }

    Act::Stay
}

pub fn draw(picker: &mut LabelPicker, frame: &mut Frame, theme: &Theme, body: Rect) {
    picker.settle(label_popup::fitting(body, picker));
    query_box::show(frame, LabelPopup { theme, picker }, body);
}
