//! The answer to each command but those with a file of their own.

use std::num::{NonZeroU32, NonZeroU64};

use imap_next::{
    imap_types::{
        command::{Command, CommandBody},
        core::{Atom, QuotedChar, Tag},
        flag::{Flag, FlagNameAttribute},
        mailbox::Mailbox,
        response::{Code, Data, Status},
        search::SearchKey,
        status::{StatusDataItem, StatusDataItemName},
    },
    server::Server,
};

use super::{
    Folder, Inbox, Opened, Refusal, Stored,
    auth::capabilities,
    code,
    fetch::{answer_fetch, contains},
    mailbox_name,
    store::refused_or_stored,
    view::View,
};

pub(super) fn respond(
    server: &mut Server,
    command: Command<'static>,
    inbox: &mut Inbox,
    opened: &Opened,
    view: &mut View,
) {
    if let CommandBody::Store { .. } = command.body {
        let status = refused_or_stored(server, inbox, command, opened);
        server.enqueue_status(status);
        return;
    }

    let inbox = &*inbox;
    let Some(folder) = selected_folder(&command.body, inbox, &opened.folder) else {
        let status = Status::no(
            Some(command.tag),
            Some(code("NONEXISTENT")),
            "Unknown Mailbox",
        );
        server.enqueue_status(status.unwrap());
        return;
    };

    if let Some(text) = refused(inbox, &command.body, folder) {
        server.enqueue_status(Status::no(Some(command.tag), None, text).unwrap());
        return;
    }

    if matches!(command.body, CommandBody::Fetch { .. }) {
        let status = answer_fetch(server, command, inbox, folder, view);
        server.enqueue_status(status);
        return;
    }

    let tag = Some(command.tag);
    match command.body {
        CommandBody::Capability => {
            server.enqueue_data(capabilities(inbox));
            server.enqueue_status(Status::ok(tag, None, "CAPABILITY completed").unwrap());
        }
        body @ (CommandBody::List { .. } | CommandBody::Status { .. }) => {
            let status = answer_folders(server, tag, body, inbox);
            server.enqueue_status(status);
        }
        CommandBody::Examine { .. } | CommandBody::Select { .. } => {
            examine(server, folder, tag, opened.writable);
        }
        CommandBody::Search {
            criteria,
            uid: true,
            ..
        } => match search(criteria.as_ref(), folder) {
            Some(uids) => {
                let uids = uids.into_iter().map(|uid| NonZeroU32::new(uid).unwrap());
                server.enqueue_data(Data::Search(uids.collect(), None));
                server.enqueue_status(Status::ok(tag, None, "SEARCH completed").unwrap());
            }
            None => {
                server.enqueue_status(Status::bad(tag, None, "not faked").unwrap());
            }
        },
        _ => {
            server.enqueue_status(Status::bad(tag, None, "not faked").unwrap());
        }
    }
}

/// The text of the `NO` that `FakeImap::refuse` has `body` answered with.
fn refused(inbox: &Inbox, body: &CommandBody<'_>, folder: &Folder) -> Option<&'static str> {
    let opens = matches!(
        body,
        CommandBody::Examine { .. } | CommandBody::Select { .. }
    );
    let fetches = matches!(body, CommandBody::Fetch { .. });
    let searches = matches!(body, CommandBody::Search { .. });
    inbox.refusals.iter().find_map(|refusal| match *refusal {
        Refusal::Open(name) if opens && name == folder.name => {
            Some("Account exceeded command or bandwidth limits")
        }
        Refusal::Fetch if fetches => Some("Internal error"),
        Refusal::FetchIn(name) if fetches && name == folder.name => Some("Internal error"),
        Refusal::Search if searches => Some("Internal error"),
        _ => None,
    })
}

/// The Folder `body` reads, `None` when it is gone. The Inbox stands in
/// for a gone one where no command reads it.
fn selected_folder<'a>(
    body: &CommandBody<'_>,
    inbox: &'a Inbox,
    selected: &str,
) -> Option<&'a Folder> {
    let reads = matches!(
        body,
        CommandBody::Examine { .. }
            | CommandBody::Select { .. }
            | CommandBody::Search { .. }
            | CommandBody::Fetch { .. }
    );
    match inbox.folder(selected) {
        None if !reads => inbox.folders.first(),
        found => found,
    }
}

/// Enqueues what a `LIST` or a `STATUS` asks for and returns its tagged status.
fn answer_folders(
    server: &mut Server,
    tag: Option<Tag<'static>>,
    body: CommandBody<'static>,
    inbox: &Inbox,
) -> Status<'static> {
    let CommandBody::Status {
        mailbox,
        item_names,
    } = body
    else {
        for folder in &inbox.folders {
            server.enqueue_data(listed(folder));
        }

        return Status::ok(tag, None, "LIST completed").unwrap();
    };

    let Some(folder) = inbox.folder(&mailbox_name(&mailbox)) else {
        return Status::no(tag, Some(code("NONEXISTENT")), "Unknown Mailbox").unwrap();
    };

    let refuses =
        |refusal: &Refusal| matches!(refusal, Refusal::Status(name) if *name == folder.name);
    if inbox.refusals.iter().any(refuses) {
        return Status::no(tag, None, "Internal error").unwrap();
    }

    let unseen = folder.messages.iter().filter(|m| !m.message.seen).count();
    let items = item_names.iter().filter_map(|name| match name {
        StatusDataItemName::Unseen => Some(StatusDataItem::Unseen(u32::try_from(unseen).unwrap())),
        StatusDataItemName::Messages => Some(StatusDataItem::Messages(
            u32::try_from(folder.messages.len()).unwrap(),
        )),
        StatusDataItemName::UidNext => Some(StatusDataItem::UidNext(
            NonZeroU32::new(folder.uid_next - folder.uid_next_lag).unwrap(),
        )),
        _ => None,
    });

    server.enqueue_data(Data::Status {
        mailbox,
        items: items.collect::<Vec<_>>().into(),
    });
    Status::ok(tag, None, "STATUS completed").unwrap()
}

/// The `LIST` line of `folder`, `/` its hierarchy delimiter as on Gmail.
fn listed(folder: &Folder) -> Data<'static> {
    let items = folder
        .attributes
        .iter()
        .map(|a| FlagNameAttribute::from(Atom::try_from(a.trim_start_matches('\\')).unwrap()))
        .collect();
    Data::List {
        items,
        delimiter: Some(QuotedChar::try_from('/').unwrap()),
        mailbox: Mailbox::try_from(folder.name.clone()).unwrap(),
    }
}

/// Answers `tag` with `READ-WRITE` when `writable`, as for a `SELECT`.
fn examine(server: &mut Server, inbox: &Folder, tag: Option<Tag<'static>>, writable: bool) {
    let exists = u32::try_from(inbox.messages.len()).unwrap();
    server.enqueue_data(Data::Exists(exists));
    server.enqueue_data(Data::Flags(vec![Flag::Seen]));
    let mut codes = vec![
        Code::UidValidity(NonZeroU32::new(inbox.uid_validity).unwrap()),
        Code::UidNext(NonZeroU32::new(inbox.uid_next - inbox.uid_next_lag).unwrap()),
    ];
    if let Some(modseq) = inbox.highest_modseq {
        codes.push(Code::HighestModSeq(NonZeroU64::new(modseq).unwrap()));
    }

    for code in codes {
        server.enqueue_status(Status::ok(None, Some(code), "fake").unwrap());
    }

    let code = if writable {
        Code::ReadWrite
    } else {
        Code::ReadOnly
    };
    server.enqueue_status(Status::ok(tag, Some(code), "opened").unwrap());
}

/// The UIDs a `UID SEARCH` matches; `None` for criteria the fake does not know.
fn search(criteria: &[SearchKey<'_>], inbox: &Folder) -> Option<Vec<u32>> {
    let max = inbox.messages.last().map_or(0, |m| m.uid);
    let mut uids = Vec::new();
    for stored in &inbox.messages {
        if matches(criteria, stored, max)? {
            uids.push(stored.uid);
        }
    }

    Some(uids)
}

fn matches(criteria: &[SearchKey<'_>], stored: &Stored, max: u32) -> Option<bool> {
    Some(match criteria {
        [SearchKey::Unseen] => !stored.message.seen,
        [SearchKey::Uid(set)] => contains(set, stored.uid, max),
        [SearchKey::Uid(set), SearchKey::Undeleted] => {
            contains(set, stored.uid, max) && !stored.deleted
        }
        [SearchKey::Or(left, right)] => {
            let either = [left, right].map(|key| matches(std::slice::from_ref(key), stored, max));
            either[0]? || either[1]?
        }
        // The relay's stand-ins for `X-GM-THRID n` and `X-GM-MSGID n`.
        [SearchKey::Header(field, value)] if field.as_ref() == b"X-GM-THRID" => {
            value.as_ref() == stored.thrid().to_string().as_bytes()
        }
        [SearchKey::Header(field, value)] if field.as_ref() == b"X-GM-MSGID" => {
            value.as_ref() == stored.msgid.to_string().as_bytes()
        }
        _ => return None,
    })
}
