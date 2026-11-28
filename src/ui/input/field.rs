use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key does to a text field.
pub enum Edit {
    /// The text is not what it was.
    Changed,
    Submit,
    Back,
    Cancel,
    Ignored,
}

/// Applies `event` to `value`: every printable key types, `q` and `j` too.
pub fn edit(value: &mut String, event: KeyEvent) -> Edit {
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    match event.code {
        _ if clears(event) => {
            let had = !value.is_empty();
            value.clear();
            changed(had)
        }
        KeyCode::Char('c') if ctrl => Edit::Cancel,
        _ if ctrl => Edit::Ignored,
        KeyCode::Char(c) => {
            value.push(c);
            Edit::Changed
        }
        KeyCode::Backspace => changed(value.pop().is_some()),
        KeyCode::Enter => Edit::Submit,
        KeyCode::Esc => Edit::Back,
        _ => Edit::Ignored,
    }
}

/// `Ctrl-U` empties a field, as in a shell, over any binding the key has
/// outside one.
pub fn clears(event: KeyEvent) -> bool {
    event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char('u')
}

/// Whether `edit` would change text on `event`, rather than leave the field.
pub fn writes(event: KeyEvent) -> bool {
    let plain = !event.modifiers.contains(KeyModifiers::CONTROL);
    clears(event) || plain && matches!(event.code, KeyCode::Char(_) | KeyCode::Backspace)
}

const fn changed(changed: bool) -> Edit {
    if changed {
        Edit::Changed
    } else {
        Edit::Ignored
    }
}
