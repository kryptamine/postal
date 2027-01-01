use std::path::PathBuf;

use crate::{
    domain::label_folder::LabelFolder, domain::shown::Shown, ui::popup::settings::Row,
    ui::popup::settings_section::Section,
};

/// What of a layer is under the pointer, for a click to take.
pub enum Hit {
    Folder(Shown),
    Label(LabelFolder),
    Tab(Section),
    Setting(Row),
    /// The Draft or the Outbox Message at this path.
    Draft(PathBuf),
}
