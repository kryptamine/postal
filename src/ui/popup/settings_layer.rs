use ratatui::{Frame, layout::Rect};

use crate::{
    ui::frame::theme::Theme,
    ui::popup::settings::Settings,
    ui::popup::settings_popup::{self, SettingsPopup},
};

pub fn draw(settings: &mut Settings, frame: &mut Frame, theme: &Theme, body: Rect) {
    settings.settle(settings_popup::fitting(body, settings));
    let popup = SettingsPopup { theme, settings };
    let mut cursor = None;
    frame.render_stateful_widget(popup, body, &mut cursor);
    if let Some(cursor) = cursor {
        frame.set_cursor_position(cursor);
    }
}
