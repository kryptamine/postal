use crossterm::event::KeyEvent;
use ratatui::{Frame, layout::Rect};

use crate::{
    domain::shown::Shown,
    ui::frame::theme::Theme,
    ui::input::keymap::Hint,
    ui::input::step::Steer,
    ui::input::step::Step,
    ui::popup::folder_picker::{FolderPicker, Purpose},
    ui::popup::hit::Hit,
    ui::popup::layer_act::Act,
    ui::popup::picker_popup::{self, PickerPopup},
    ui::popup::query_box,
    ui::popup::query_list::{Pressed, SELECT},
};

pub const HINTS: &[Hint] = &[
    SELECT,
    Hint {
        keys: "enter",
        description: "open",
    },
    Hint {
        keys: "esc",
        description: "close",
    },
];

pub fn key(picker: &mut FolderPicker, key: KeyEvent) -> Act {
    match picker.list.key(key) {
        Pressed::Enter => choose(picker),
        Pressed::Done(act) => act,
    }
}

/// Shows the Folder clicked. One to move Messages to is only selected: no
/// click moves mail.
pub fn click(picker: &mut FolderPicker, hit: &Hit) -> Act {
    let listed = match hit {
        Hit::Folder(folder) => picker.select(folder),
        Hit::Label(_) | Hit::Tab(_) | Hit::Setting(_) | Hit::Draft(_) => false,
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
    query_box::show(frame, popup, body);
}
