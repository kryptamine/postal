use ratatui::{Frame, layout::Rect};

use crate::{
    ui::frame::theme::Theme,
    ui::input::keymap::Hint,
    ui::popup::settings::Settings,
    ui::popup::settings_mode,
    ui::popup::settings_popup::{self, SettingsPopup},
};

const TYPING: &[Hint] = &[
    Hint {
        keys: "enter",
        description: "save",
    },
    Hint {
        keys: "esc",
        description: "cancel",
    },
];

/// While a setting is typed every character is its own, so only these keys
/// act.
pub const fn hints(settings: &Settings) -> Option<&'static [Hint]> {
    match settings.mode() {
        settings_mode::Mode::Typing(..) => Some(TYPING),
        settings_mode::Mode::Browsing | settings_mode::Mode::Unlinking(_) => None,
    }
}

pub fn draw(settings: &mut Settings, frame: &mut Frame, theme: &Theme, body: Rect) {
    settings.settle(settings_popup::fitting(body, settings));
    let popup = SettingsPopup { theme, settings };
    let mut cursor = None;
    frame.render_stateful_widget(popup, body, &mut cursor);
    if let Some(cursor) = cursor {
        frame.set_cursor_position(cursor);
    }
}
