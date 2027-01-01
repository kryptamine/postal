//! Gmail's labels put on and taken off, by a test or a `STORE`, and its
//! items of a `FETCH`, `X-GM-LABELS` told from the Folders that hold a
//! Message, as on Gmail.

use std::num::NonZeroU32;

use imap_next::{
    imap_types::{
        command::{Command, CommandBody},
        core::Vec1,
        fetch::MessageDataItem,
        flag::{Flag, StoreType},
        response::{Data, Status},
    },
    server::Server,
};

use super::{
    super::relay::{GmailItems, LABEL_KEYWORD},
    FakeImap, Folder, INBOX, Inbox, Opened, Stored,
    fetch::fetched,
};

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

    /// Renames the label `from`, or deletes it for `None`, as on Gmail's web:
    /// `all_mail` has a higher mod-sequence, and none of its Messages has.
    pub fn rename_label(&self, from: &str, to: Option<&str>, all_mail: &str) {
        let mut state = self.inbox.lock().unwrap();
        match to {
            Some(to) => to.clone_into(&mut state.folder_mut(from).name),
            None => state.folders.retain(|f| f.name != from),
        }

        state.folder_mut(all_mail).bump();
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

/// The label the relay had `flag` stand for.
pub(super) fn stands_for(flag: &Flag<'_>) -> Option<String> {
    let keyword = flag.to_string();
    let hex = keyword.strip_prefix(LABEL_KEYWORD)?.as_bytes();
    let bytes = hex
        .chunks(2)
        .map(|digits| u8::from_str_radix(std::str::from_utf8(digits).unwrap(), 16).unwrap());
    Some(String::from_utf8(bytes.collect()).unwrap())
}

/// A `UID STORE ±X-GM-LABELS` of `label` in the Folder `opened`, as Gmail
/// does it: `OK` with nothing done for that Folder's own label, and a label
/// put on that is not listed yet is made.
pub(super) fn store(
    server: &mut Server,
    inbox: &mut Inbox,
    command: Command<'static>,
    opened: &Opened,
    label: &str,
) -> Status<'static> {
    let tag = Some(command.tag);
    let CommandBody::Store {
        sequence_set,
        kind,
        uid: true,
        ..
    } = command.body
    else {
        return Status::bad(tag, None, "not faked").unwrap();
    };

    let Some(folder) = inbox.folder(&opened.folder).filter(|_| opened.writable) else {
        return Status::no(tag, None, "STORE needs a Folder selected read-write").unwrap();
    };

    let named: Vec<_> = fetched(folder, &sequence_set, true, None)
        .map(|(seq, stored)| (seq, stored.uid, stored.msgid, stored.message.clone()))
        .collect();
    if label != opened.folder {
        if inbox.folder(label).is_none() {
            inbox.folders.push(Folder::new(label, &[]));
        }

        for (_, _, msgid, message) in &named {
            let labelled = inbox.folder_mut(label);
            let held = labelled.messages.iter().any(|m| m.msgid == *msgid);
            match kind {
                StoreType::Add if !held => drop(labelled.push(*msgid, message.clone())),
                StoreType::Remove if held => {
                    labelled.bump();
                    labelled.messages.retain(|m| m.msgid != *msgid);
                }
                _ => continue,
            }

            inbox.raise(*msgid);
        }
    }

    // The relay adds the labels each has now.
    for (seq, uid, ..) in named {
        let uid = MessageDataItem::Uid(NonZeroU32::new(uid).unwrap());
        server.enqueue_data(Data::Fetch {
            seq: NonZeroU32::new(seq).unwrap(),
            items: Vec1::from(uid),
        });
    }

    Status::ok(tag, None, "STORE completed").unwrap()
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
