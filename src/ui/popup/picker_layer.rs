use crossterm::event::KeyEvent;
use ratatui::{Frame, layout::Rect};

use crate::{
    domain::shown::Shown,
    ui::exit::Exit,
    ui::frame::theme::Theme,
    ui::input::field::{self, Stroke},
    ui::input::keymap::{Hint, Key},
    ui::input::step::Steer,
    ui::input::step::Step,
    ui::popup::folder_picker::{FolderPicker, Purpose},
    ui::popup::hit::Hit,
    ui::popup::layer_act::Act,
    ui::popup::picker_popup::{self, PickerPopup},
};

#[derive(Clone, Copy)]
enum PickerKey {
    Down,
    Up,
    Open,
    Close,
}

struct Row {
    hint: Hint,
    keys: &'static [(Key, PickerKey)],
}

const ROWS: [Row; 3] = [
    Row {
        hint: Hint {
            keys: "↑↓ ^n/^p",
            description: "select",
        },
        keys: &[
            (Key::Down, PickerKey::Down),
            (Key::Up, PickerKey::Up),
            (Key::Ctrl("n"), PickerKey::Down),
            (Key::Ctrl("p"), PickerKey::Up),
        ],
    },
    Row {
        hint: Hint {
            keys: "enter",
            description: "open",
        },
        keys: &[(Key::Enter, PickerKey::Open)],
    },
    Row {
        hint: Hint {
            keys: "esc",
            description: "close",
        },
        keys: &[(Key::Esc, PickerKey::Close)],
    },
];

pub const HINTS: &[Hint] = &{
    let mut hints = [ROWS[0].hint; ROWS.len()];
    let mut i = 0;
    while i < ROWS.len() {
        hints[i] = ROWS[i].hint;
        i += 1;
    }

    hints
};

/// The Folder Picker takes every key; every character is the Query's.
pub fn key(picker: &mut FolderPicker, key: KeyEvent) -> Act {
    let mut bound = ROWS.iter().flat_map(|row| row.keys);
    match bound.find(|(k, _)| k.matches(key)) {
        Some((_, PickerKey::Down)) => picker.down(),
        Some((_, PickerKey::Up)) => picker.up(),
        Some((_, PickerKey::Open)) => return choose(picker),
        Some((_, PickerKey::Close)) => return Act::Close(Step::Stay),
        None => match field::stroke(key) {
            Some(Stroke::Change(change)) => picker.edit(change),
            Some(Stroke::Cancel) => return Act::Step(Step::Exit(Exit::Quit)),
            // The rows took Enter and Esc.
            Some(Stroke::Submit | Stroke::Back) | None => {}
        },
    }

    Act::Stay
}

/// Shows the Folder clicked. One to move Messages to is only selected: no
/// click moves mail.
pub fn click(picker: &mut FolderPicker, hit: &Hit) -> Act {
    let listed = match hit {
        Hit::Folder(folder) => picker.select(folder),
        Hit::Tab(_) | Hit::Setting(_) | Hit::Draft(_) => false,
    };

    match picker.purpose() {
        Purpose::Show if listed => choose(picker),
        Purpose::Show | Purpose::MoveTo(_) => Act::Stay,
    }
}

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

pub fn draw(picker: &mut FolderPicker, frame: &mut Frame, theme: &Theme, body: Rect) {
    picker.settle(picker_popup::fitting(body, picker));
    let popup = PickerPopup { theme, picker };
    let mut cursor = None;
    frame.render_stateful_widget(popup, body, &mut cursor);
    if let Some(cursor) = cursor {
        frame.set_cursor_position(cursor);
    }
}
