use std::borrow::Cow;

/// `text` without its control characters but `\n` and `\t`: mail is
/// untrusted, and an escape printed as it is would be a command.
pub fn printable(text: &str) -> Cow<'_, str> {
    let refused = |c: char| c.is_control() && !matches!(c, '\n' | '\t');
    if text.contains(refused) {
        Cow::Owned(text.replace(refused, ""))
    } else {
        Cow::Borrowed(text)
    }
}
