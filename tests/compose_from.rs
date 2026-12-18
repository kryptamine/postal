//! With several Accounts a Draft opens on a `From:` line naming its
//! Account; another Account's address there sends it from that Account,
//! under that Account's signature, and any other address refuses its Send.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

use mail_parser::MessageParser;
use support::{
    editor::{saved, sending},
    fake_imap::{APP_PASSWORD, EMAIL, FakeImap, FakeMessage},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
    picker::picked,
    quit,
};
use tempfile::TempDir;
use termlens::{Key, Screen, Terminal};

const OTHER: &str = "me@icloud.example";

/// Two Accounts, each signing and sending through its own SMTP server; the
/// first Account's Message is the newer, so the top row.
struct Two {
    _imap: (FakeImap, FakeImap),
    smtp: (FakeSmtp, FakeSmtp),
    home: Home,
}

fn two() -> Two {
    let first = FakeImap::start(vec![FakeMessage::new(
        "Alice",
        "Alpha news",
        "2024-03-02T09:00:00Z",
    )]);
    let second = FakeImap::start(vec![FakeMessage::new(
        "Bob",
        "Bravo notes",
        "2024-03-01T09:00:00Z",
    )]);
    second.as_icloud();
    let smtp = (FakeSmtp::start(), FakeSmtp::start());
    let server = |port: u16| format!("host = \"127.0.0.1\"\nport = {port}\ntls = false\n");
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\nsignature = \"First\"\n\n[imap]\n{}\n[smtp]\n{}\n\
         [secrets]\nstore = \"file\"\n{}\n\
         [[account]]\nemail = \"{OTHER}\"\nprovider = \"icloud\"\nsignature = \"Second\"\n\n\
         [account.imap]\n{}\n[account.smtp]\n{}",
        server(first.port),
        server(smtp.0.port),
        fake_oauth::shared().config(),
        server(second.port),
        server(smtp.1.port),
    ));
    let secret = home.secret_path_of(OTHER);
    fs::write(&secret, format!("{APP_PASSWORD}\n")).unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    Two {
        _imap: (first, second),
        smtp,
        home,
    }
}

/// `$EDITOR`: it keeps a copy of the Draft as it opened, then fills in the
/// recipient and the subject, and writes `from` on the `From:` line.
struct Editor {
    dir: TempDir,
}

impl Editor {
    fn from(from: &str) -> Self {
        let editor = Self {
            dir: tempfile::tempdir().unwrap(),
        };

        let script = format!(
            "cd '{dir}'\ncp \"$1\" opened\n\
             sed -e 's/^From: .*/From: {from}/' -e 's/^To: $/To: bob@example.com/' \
             -e 's/^Subject: $/Subject: Hello/' opened > \"$1\"\n",
            dir = editor.dir.path().display()
        );
        fs::write(editor.script(), script).unwrap();
        editor
    }

    fn script(&self) -> PathBuf {
        self.dir.path().join("editor.sh")
    }

    fn opened(&self) -> String {
        fs::read_to_string(self.dir.path().join("opened")).unwrap()
    }

    fn command(&self) -> String {
        format!("sh '{}'", self.script().display())
    }
}

fn postal(home: &Home, editor: &str) -> Terminal {
    home.terminal()
        .size(120, 30)
        .env("EDITOR", editor)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn both(screen: &Screen) -> bool {
    screen.contains("Alpha news") && screen.contains("Bravo notes")
}

/// A Compose on the first Account's Message, sent by its editor.
fn composed_and_sent(two: &Two, editor: &Editor) -> Terminal {
    let mut t = postal(&two.home, &sending(&editor.command()));
    t.wait_until(both).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Char('c')).unwrap();
    t
}

fn body(data: &str) -> String {
    let message = MessageParser::default().parse(data.as_bytes()).unwrap();
    message.body_text(0).unwrap().into_owned()
}

#[test]
fn a_draft_goes_out_from_the_account_its_from_names_under_its_signature() {
    let two = two();
    let editor = Editor::from(OTHER);
    let mut t = composed_and_sent(&two, &editor);
    t.wait_until(|s| s.contains("Sent") && both(s)).unwrap();
    quit(t);

    assert_eq!(
        editor.opened(),
        format!("From: {EMAIL}\nTo: \nCc: \nSubject: \n\n\n-- \nFirst\n")
    );
    assert!(two.smtp.0.received().is_empty());
    let received = two.smtp.1.received();
    assert_eq!(received.len(), 1);
    assert_eq!(received[0].mail_from, OTHER);
    assert_eq!(body(&received[0].data), "\r\n-- \r\nSecond\r\n");
}

// The notes follow the line, so the Draft is listed under its sender too.
#[test]
fn local_drafts_lists_a_draft_under_the_account_its_from_names() {
    let two = two();
    let editor = Editor::from(OTHER);
    let mut t = postal(&two.home, &editor.command());
    t.wait_until(both).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(saved).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.send_str("local").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f == "Local Drafts"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| {
        (0..s.rows()).any(|row| {
            let line = s.row_text(row);
            line.contains("bob@example.com") && line.contains(OTHER)
        })
    })
    .unwrap();
    quit(t);
}

/// A Draft whose `From:` the editor set to `from`: its preview says
/// `reason`, and neither its editor's Send nor `y` sends it.
fn refused(from: &str, reason: &str) {
    let two = two();
    let editor = Editor::from(from);
    let mut t = composed_and_sent(&two, &editor);
    t.wait_until(|s| s.contains(reason) && s.contains("y send"))
        .unwrap();
    t.send(Key::Char('y')).unwrap();
    t.wait_until(|s| s.contains(reason) && s.contains("y send"))
        .unwrap();
    quit(t);
    // A Send moves the Draft to the Outbox before any server hears of it.
    let queued = fs::read_dir(two.home.outbox_dir()).map_or(0, Iterator::count);
    assert_eq!(queued, 0);
    assert!(two.smtp.0.received().is_empty());
    assert!(two.smtp.1.received().is_empty());
}

#[test]
fn a_from_that_is_no_account_refuses_send() {
    refused(
        "nobody@example.com",
        "`From` is not an Account: nobody@example.com",
    );
}

#[test]
fn a_from_that_does_not_parse_refuses_send() {
    refused(
        "not an address",
        "`From` holds a bad address: not an address",
    );
}

#[test]
fn with_one_account_a_draft_has_no_from() {
    let (imap, smtp) = (FakeImap::start(Vec::new()), FakeSmtp::start());
    let home = Home::for_servers(&imap, &smtp);
    let editor = Editor::from(OTHER);
    let mut t = postal(&home, &sending(&editor.command()));
    t.wait_until(|s| s.contains("Inbox")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent")).unwrap();
    quit(t);
    assert_eq!(editor.opened(), "To: \nCc: \nSubject: \n\n");
    assert_eq!(smtp.received()[0].mail_from, EMAIL);
}

#[test]
fn a_reply_opens_on_the_from_of_the_account_it_reached_and_changes_its_signature() {
    let two = two();
    let editor = Editor::from(OTHER);
    let mut t = postal(&two.home, &sending(&editor.command()));
    t.wait_until(both).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Char('r')).unwrap();
    t.wait_until(|s| s.contains("Sent") && both(s)).unwrap();
    quit(t);

    assert!(editor.opened().starts_with(&format!("From: {EMAIL}\nTo: ")));
    assert!(editor.opened().contains("\n-- \nFirst\n"));
    let received = two.smtp.1.received();
    assert_eq!(received.len(), 1);
    let body = body(&received[0].data);
    assert!(body.contains("-- \r\nSecond\r\n") && !body.contains("First"));
}
