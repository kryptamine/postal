//! Gmail's items of a `FETCH`, `X-GM-LABELS` told from the Folders that hold
//! a Message, as on Gmail.

use super::{super::relay::GmailItems, INBOX, Inbox, Stored};

/// Gmail's own labels, by the special use `LIST` gives their Folders.
const OWN: [(&str, &str); 4] = [
    ("\\Sent", "\\Sent"),
    ("\\Drafts", "\\Draft"),
    ("\\Flagged", "\\Starred"),
    ("\\Important", "\\Important"),
];

pub(super) fn items(inbox: &Inbox, open: &str, uid: u32) -> Option<GmailItems> {
    let message = inbox.folder(open)?.messages.iter().find(|m| m.uid == uid)?;
    Some(GmailItems {
        msgid: message.msgid,
        thrid: message.thrid(),
        labels: listed(inbox, open, message),
    })
}

/// Without the label of the open Folder, as Gmail does.
fn listed(inbox: &Inbox, open: &str, message: &Stored) -> String {
    let others = inbox.folders.iter().filter(|f| f.name != open);
    let mut labels: Vec<String> = others
        .filter(|f| !f.apart() && !f.attributes.contains(&"\\All"))
        .filter(|f| f.messages.iter().any(|m| m.msgid == message.msgid))
        .map(|f| {
            if f.name == INBOX {
                return "\\Inbox".to_owned();
            }

            let own = OWN.iter().find(|(used, _)| f.attributes.contains(used));
            own.map_or_else(|| f.name.clone(), |&(_, label)| label.to_owned())
        })
        .collect();
    if message.message.starred && !labels.iter().any(|label| label == "\\Starred") {
        labels.push("\\Starred".to_owned());
    }

    let written: Vec<_> = labels.iter().map(|label| astring(label)).collect();
    format!("({})", written.join(" "))
}

/// A name of letters alone goes bare; Gmail quotes the rest, its own
/// `"\\Inbox"` too, with the backslash escaped.
fn astring(label: &str) -> String {
    if label.chars().all(|c| c.is_ascii_alphanumeric()) {
        return label.to_owned();
    }

    format!("\"{}\"", label.replace('\\', "\\\\").replace('"', "\\\""))
}
