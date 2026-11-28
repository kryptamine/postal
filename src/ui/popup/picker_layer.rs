use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{Frame, layout::Rect};

use crate::{
    domain::shown::Shown,
    ui::exit::Exit,
    ui::frame::theme::Theme,
    ui::input::field::{self, Stroke},
    ui::input::keymap::{self, Hint},
    ui::input::step::Steer,
    ui::input::step::Step,
    ui::popup::folder_picker::{FolderPicker, Purpose},
    ui::popup::layer_act::Act,
    ui::popup::picker_popup::PickerPopup,
};

/// `key` reads these keys; change the two together.
pub const HINTS: &[Hint] = &[
    Hint {
        keys: "↑↓",
        description: "select",
    },
    Hint {
        keys: "enter",
        description: "open",
    },
    Hint {
        keys: "esc",
        description: "close",
    },
];

/// The Folder Picker takes every key; every character is the Query's.
pub fn key(picker: &mut FolderPicker, key: KeyEvent) -> Act {
    if !keymap::pressed(key) {
        return Act::Stay;
    }

    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('n') if ctrl => picker.down(),
        KeyCode::Char('p') if ctrl => picker.up(),
        KeyCode::Down => picker.down(),
        KeyCode::Up => picker.up(),
        _ => match field::stroke(key) {
            Some(Stroke::Change(change)) => picker.edit(change),
            Some(Stroke::Submit) => return choose(picker),
            Some(Stroke::Back) => return Act::Close(Step::Stay),
            Some(Stroke::Cancel) => return Act::Step(Step::Exit(Exit::Quit)),
            None => {}
        },
    }

    Act::Stay
}

/// Shows the selected Folder, or moves Messages to it.
fn choose(picker: &FolderPicker) -> Act {
    match (picker.purpose(), picker.chosen()) {
        (Purpose::MoveTo(_), Some(Shown::Folder(folder))) => {
            Act::Close(Step::Steer(Steer::MoveTo(folder.clone())))
        }
        (_, Some(Shown::LocalDrafts)) => Act::Close(Step::LocalDrafts),
        (_, Some(folder)) => Act::Close(Step::Steer(Steer::Show(folder.clone()))),
        (_, None) => Act::Stay,
    }
}

pub fn draw(picker: &FolderPicker, frame: &mut Frame, theme: &Theme, body: Rect) {
    let popup = PickerPopup { theme, picker };
    let mut cursor = None;
    frame.render_stateful_widget(popup, body, &mut cursor);
    if let Some(cursor) = cursor {
        frame.set_cursor_position(cursor);
    }
}
