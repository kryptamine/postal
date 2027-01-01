use std::borrow::Cow;

/// `name` without the escapes of a quoted string, which imap-proto leaves in.
/// Any other backslash stays: a name sent as a literal has none escaped.
pub fn unescaped(name: &str) -> Cow<'_, str> {
    if !name.contains('\\') {
        return Cow::Borrowed(name);
    }

    let mut plain = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = (c == '\\').then(|| chars.next_if(|next| matches!(next, '\\' | '"')));
        plain.push(escaped.flatten().unwrap_or(c));
    }

    Cow::Owned(plain)
}
