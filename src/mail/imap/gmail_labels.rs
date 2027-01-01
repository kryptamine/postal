use std::borrow::Cow;

use async_imap::imap_proto::AttributeValue;

use crate::domain::{
    folder_name::{FolderName, INBOX},
    labels::Labels,
    modified_utf7,
};

/// Under which Gmail lists its own Folders, by the language of the Account.
const OWN: [&str; 2] = ["[Gmail]", "[Google Mail]"];

/// The Labels of a Message fetched from `folder`, whose own Label
/// `X-GM-LABELS` leaves out; none when the server did not send the item.
pub fn read(attributes: &[AttributeValue<'_>], folder: &FolderName) -> Labels {
    let mut labels = Labels::default();
    let listed = attributes.iter().find_map(|a| match a {
        AttributeValue::GmailLabels(listed) => Some(listed),
        _ => None,
    });
    let Some(listed) = listed else {
        return labels;
    };

    // Gmail's own start with a backslash, as `\Inbox`.
    let listed = listed.iter().filter(|name| !name.starts_with('\\'));
    for name in listed {
        labels.add(&decoded(name));
    }

    if is_label(folder.as_str()) {
        labels.add(&decoded(folder.as_str()));
    }

    labels
}

fn is_label(folder: &str) -> bool {
    let root = folder.split('/').next().unwrap_or(folder);
    !folder.eq_ignore_ascii_case(INBOX) && !OWN.contains(&root)
}

/// `name` as people read it, a control character a space.
fn decoded(name: &str) -> String {
    let name = unescaped(name);
    let name = modified_utf7::decode(&name);
    name.replace(char::is_control, " ")
}

/// imap-proto leaves the escapes of a quoted string in.
fn unescaped(name: &str) -> Cow<'_, str> {
    if !name.contains('\\') {
        return Cow::Borrowed(name);
    }

    let mut plain = String::with_capacity(name.len());
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        plain.extend(if c == '\\' { chars.next() } else { Some(c) });
    }

    Cow::Owned(plain)
}
