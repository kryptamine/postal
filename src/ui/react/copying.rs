use crate::{ui::error::Error, ui::outside::clipboard, ui::run::Model, ui::state::toast::Toast};

/// Puts `text` on the clipboard and says so, unless it is all blank.
pub fn copy(model: &mut Model, text: &str) -> Result<(), Error> {
    if text.trim().is_empty() {
        return Ok(());
    }

    clipboard::copy(text).map_err(Error::Terminal)?;
    // herdr shows a notice of its own for OSC 52.
    if std::env::var_os("HERDR_ENV").is_none_or(|set| set != "1") {
        model.ui.screen.toast_unless_held(Toast::new("Copied"));
    }

    Ok(())
}
