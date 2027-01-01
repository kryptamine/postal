//! `UID STORE` of the flags the fake keeps, and of Gmail's labels.

use imap_next::{
    imap_types::{
        command::{Command, CommandBody},
        flag::Flag,
        flag::{StoreResponse, StoreType},
        response::Status,
    },
    server::Server,
};

use super::{Inbox, Opened, Refusal, Stored, fetch::fetched, labels, message::FakeMessage};

/// A plain `NO` while `FakeImap::refuse` refuses every `STORE`, else `store`.
pub(super) fn refused_or_stored(
    server: &mut Server,
    inbox: &mut Inbox,
    command: Command<'static>,
    opened: &Opened,
) -> Status<'static> {
    if inbox.refusals.contains(&Refusal::Store) {
        return Status::no(Some(command.tag), None, "Internal error").unwrap();
    }

    if let CommandBody::Store { flags, .. } = &command.body
        && let Some(label) = flags.first().and_then(labels::stands_for)
    {
        let refused = |r: &Refusal| matches!(r, Refusal::Label(name) if *name == label);
        if inbox.refusals.iter().any(refused) {
            let text = format!("Invalid Arguments: Label name is not allowed: {label}");
            return Status::bad(Some(command.tag), None, text).unwrap();
        }

        return labels::store(server, inbox, command, opened, &label);
    }

    store(inbox, command, opened)
}

/// Applies a `UID STORE` of `\Seen`, `\Flagged` or `\Answered` to the Folder
/// `opened`, and the first two to each copy of its Messages in other Folders,
/// as Gmail shares them; refused unless it was `SELECT`ed.
fn store(inbox: &mut Inbox, command: Command<'static>, opened: &Opened) -> Status<'static> {
    let tag = Some(command.tag);
    let CommandBody::Store {
        sequence_set,
        kind,
        response: StoreResponse::Silent,
        flags,
        uid: true,
        ..
    } = command.body
    else {
        return Status::bad(tag, None, "not faked").unwrap();
    };

    let Some(folder) = inbox.folder(&opened.folder).filter(|_| opened.writable) else {
        return Status::no(tag, None, "STORE needs a Folder selected read-write").unwrap();
    };

    let added = |flag| kind == StoreType::Add && flags.contains(&flag);
    let only_here: Option<fn(&mut Stored)> = if added(Flag::Deleted) {
        Some(|stored| stored.deleted = true)
    } else if added(Flag::Answered) {
        Some(|stored| stored.message.answered = true)
    } else {
        None
    };

    if let Some(mark) = only_here {
        let uids: Vec<u32> = fetched(folder, &sequence_set, true, None)
            .map(|(_, stored)| stored.uid)
            .collect();
        let folder = inbox.folder_mut(&opened.folder);
        for uid in uids {
            mark(folder.stored(uid));
        }

        return Status::ok(tag, None, "STORE completed").unwrap();
    }

    let shared: fn(&mut FakeMessage) -> &mut bool = if flags.contains(&Flag::Seen) {
        |message| &mut message.seen
    } else if flags.contains(&Flag::Flagged) {
        |message| &mut message.starred
    } else {
        return Status::ok(tag, None, "STORE completed").unwrap();
    };
    let set = match kind {
        StoreType::Add => true,
        StoreType::Remove => false,
        StoreType::Replace => return Status::bad(tag, None, "not faked").unwrap(),
    };

    let msgids: Vec<u64> = fetched(folder, &sequence_set, true, None)
        .map(|(_, stored)| stored.msgid)
        .collect();
    share(inbox, &msgids, shared, set);
    Status::ok(tag, None, "STORE completed").unwrap()
}

/// Sets the flag `of` a Message to `set` on every copy of `msgids`.
fn share(inbox: &mut Inbox, msgids: &[u64], of: fn(&mut FakeMessage) -> &mut bool, set: bool) {
    for folder in &mut inbox.folders {
        let copies: Vec<u32> = folder
            .messages
            .iter_mut()
            .filter_map(|m| {
                let changes = msgids.contains(&m.msgid) && *of(&mut m.message) != set;
                changes.then_some(m.uid)
            })
            .collect();
        for uid in copies {
            let modseq = folder.bump();
            let stored = folder.stored(uid);
            stored.modseq = modseq;
            *of(&mut stored.message) = set;
        }
    }
}
