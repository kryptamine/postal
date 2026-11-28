use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key does in a text field.
#[derive(Clone, Copy)]
pub enum Stroke {
    Change(Change),
    Submit,
    Back,
    Cancel,
}

/// A change to a field's text.
#[derive(Clone, Copy)]
pub enum Change {
    Type(char),
    Erase,
    /// `Ctrl-U`, as in a shell.
    Clear,
}

/// The stroke `event` is in a text field: every printable key types, `q`
/// and `j` too. `None` for a key a field leaves to its screen.
pub const fn stroke(event: KeyEvent) -> Option<Stroke> {
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    match event.code {
        KeyCode::Char('u') if ctrl => Some(Stroke::Change(Change::Clear)),
        KeyCode::Char('c') if ctrl => Some(Stroke::Cancel),
        _ if ctrl => None,
        KeyCode::Char(c) => Some(Stroke::Change(Change::Type(c))),
        KeyCode::Backspace => Some(Stroke::Change(Change::Erase)),
        KeyCode::Enter => Some(Stroke::Submit),
        KeyCode::Esc => Some(Stroke::Back),
        _ => None,
    }
}

impl Change {
    /// Whether `value` is not what it was.
    pub fn apply(self, value: &mut String) -> bool {
        match self {
            Self::Type(c) => value.push(c),
            Self::Erase => return value.pop().is_some(),
            Self::Clear if value.is_empty() => return false,
            Self::Clear => value.clear(),
        }

        true
    }
}
