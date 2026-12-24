use std::path::PathBuf;

use crate::{domain::shown::Shown, ui::popup::settings::Row, ui::popup::settings_section::Section};

/// What of a layer is under the pointer, for a click to take.
pub enum Hit {
    Folder(Shown),
    Tab(Section),
    Setting(Row),
    /// The Draft or the Outbox Message at this path.
    Draft(PathBuf),
}
