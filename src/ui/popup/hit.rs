use crate::{domain::shown::Shown, ui::popup::settings::Row, ui::popup::settings_section::Section};

/// What of a popup is under the pointer, for a click to take.
pub enum Hit {
    Outside,
    Folder(Shown),
    Tab(Section),
    Setting(Row),
}
