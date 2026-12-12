//! What a 120-column screen shows outside the Preview.

use termlens::Screen;

/// The Message List's columns beside the Preview at 120 columns.
pub const LIST: usize = 42;

/// The Message List's rows, top to bottom.
pub fn list(screen: &Screen) -> String {
    (0..screen.rows())
        .map(|row| screen.row_text(row).chars().take(LIST).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn hint_line(screen: &Screen) -> String {
    screen.row_text(screen.rows() - 1)
}
