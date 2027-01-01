//! Gmail's labels put on and taken off, and its items of a `FETCH`,
//! `X-GM-LABELS` told from the Folders that hold a Message, as on Gmail.

use super::{super::relay::GmailItems, FakeImap, INBOX, Inbox, Stored};

/// Gmail's own labels, by the special use `LIST` gives their Folders.
const OWN: [(&str, &str); 4] = [
    ("\\Sent", "\\Sent"),
    ("\\Drafts", "\\Draft"),
    ("\\Flagged", "\\Starred"),
    ("\\Important", "\\Important"),
];

impl FakeImap {
    /// Puts the label `folder`, listed already, on the Inbox's Message `uid`.
    pub fn label(&self, uid: u32, folder: &str) {
        let mut state = self.inbox.lock().unwrap();
        let stored = state.inbox().stored(uid);
        let (msgid, message) = (stored.msgid, stored.message.clone());
        state.raise(msgid);
        state.folder_mut(folder).push(msgid, message);
    }

    /// Takes the label `folder` off the Inbox's Message `uid`.
    pub fn unlabel(&self, uid: u32, folder: &str) {
        let mut state = self.inbox.lock().unwrap();
        let msgid = state.inbox().stored(uid).msgid;
        let labelled = state.folder_mut(folder);
        labelled.bump();
        labelled.messages.retain(|m| m.msgid != msgid);
        state.raise(msgid);
    }
}

impl Inbox {
    /// Raises the mod-sequence of each copy of `msgid`, as Gmail does once
    /// its labels change; no idling client hears of it.
    pub(super) fn raise(&mut self, msgid: u64) {
        for folder in &mut self.folders {
            let copy = folder.messages.iter().find(|m| m.msgid == msgid);
            let Some(uid) = copy.map(|m| m.uid) else {
                continue;
            };

            let modseq = folder.bump();
            folder.stored(uid).modseq = modseq;
        }
    }
}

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
