//! A desktop notification for new Unread mail in an Inbox, through the
//! fake `osascript` and `notify-send` ahead on `PATH`, a fake Postal.app,
//! or the terminal's own escape.

use crate::support;

use std::fs;

use support::{
    ahead, escape,
    fake_body::FakeBody,
    fake_imap::{EMAIL, FakeImap, FakeMessage, Outage},
    home::Home,
    notifier::Notifier,
    picker::picked,
    quit, wait_for,
};
use termlens::{Key, Terminal, TerminalBuilder};

/// Delivers one more new Message and waits for its notification to follow
/// `before`: one that was not to come would have come ahead of it.
fn last(server: &FakeImap, notifier: &Notifier, before: &[&str]) {
    server.deliver(message("Zoe", "Last one", "2024-07-01T00:00:00Z").unread());
    let mut expected: Vec<String> = before.iter().map(|&n| n.to_owned()).collect();
    expected.push("Zoe | Last one".to_owned());
    assert_eq!(notifier.wait_for(expected.len()), expected);
}

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

fn inbox() -> FakeImap {
    FakeImap::start(vec![message(
        "Alice",
        "Weekly notes",
        "2024-03-02T09:00:00Z",
    )])
}

/// `config.toml` for `server`, with `notify` set when given.
fn home(server: &FakeImap, notify: Option<&str>) -> Home {
    let home = Home::for_server(server);
    if let Some(notify) = notify {
        let config = fs::read_to_string(home.config_path()).unwrap();
        fs::write(
            home.config_path(),
            format!("notify = \"{notify}\"\n{config}"),
        )
        .unwrap();
    }

    home
}

fn builder(home: &Home, notifier: &Notifier) -> TerminalBuilder {
    home.terminal().size(120, 30).env("PATH", notifier.path())
}

/// Postal once the Inbox shows and the sync connection idles on it.
fn idling(server: &FakeImap, t: TerminalBuilder) -> Terminal {
    let mut t = t.spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

// By default the user is told only while looking elsewhere: mail that
// comes while the terminal has focus is in plain sight already.
#[test]
fn new_mail_notifies_once_only_while_the_terminal_has_no_focus() {
    let server = inbox();
    let home = home(&server, None);
    let notifier = Notifier::new();
    let mut t = idling(&server, builder(&home, &notifier));
    t.focus_in().unwrap();

    server.deliver(message("Bob", "Seen arriving", "2024-06-01T00:00:00Z").unread());
    t.wait_until(|s| s.contains("Seen arriving")).unwrap();

    t.focus_out().unwrap();
    server.deliver(message("Erin", "Brand new", "2024-06-02T00:00:00Z").unread());
    t.wait_until(|s| s.contains("Brand new")).unwrap();
    assert_eq!(notifier.wait_for(1), ["Erin | Brand new"]);

    t.focus_in().unwrap();
    server.deliver(message("Finn", "Back again", "2024-06-03T00:00:00Z").unread());
    t.wait_until(|s| s.contains("Back again")).unwrap();
    t.focus_out().unwrap();
    last(&server, &notifier, &["Erin | Brand new"]);
    quit(t);
}

// Mail read elsewhere already, or sent by the Account to itself, is no news.
#[test]
fn mail_seen_already_or_from_the_account_notifies_of_nothing() {
    let server = inbox();
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let t = idling(&server, builder(&home, &notifier));

    server.deliver(message("Bob", "Read on the phone", "2024-06-01T00:00:00Z"));
    let mut own = message("Me", "Note to self", "2024-06-02T00:00:00Z").unread();
    own.from_address = EMAIL;
    server.deliver(own);
    server.deliver(message("Erin", "Brand new", "2024-06-03T00:00:00Z").unread());
    assert_eq!(notifier.wait_for(1), ["Erin | Brand new"]);
    last(&server, &notifier, &["Erin | Brand new"]);
    quit(t);
}

// IDLE watches the shown Folder alone; `STATUS` finds the Inbox's new mail,
// and what one look finds comes as one notification.
#[test]
fn new_mail_in_the_inbox_notifies_while_another_folder_shows() {
    let server = inbox();
    server.add_folder(
        "Work",
        &[],
        vec![message("Carol", "Quarterly plan", "2024-01-15T12:00:00Z")],
    );
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let mut t = idling(
        &server,
        builder(&home, &notifier).env("POSTAL_INBOX_POLL", "1"),
    );
    t.send(Key::Char('f')).unwrap();
    t.send_str("Work").unwrap();
    // The Cache lists the Inbox alone until the server's list comes.
    t.snapshot_after(|s| matches!(&picked(s)[..], [work] if work.starts_with("Work")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Quarterly plan") && !s.contains("Weekly notes"))
        .unwrap();

    server.clear_commands();
    server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    server.deliver(message("Finn", "Also new", "2024-06-02T00:00:00Z").unread());
    server.deliver(message("Erin", "And another", "2024-06-03T00:00:00Z").unread());
    assert_eq!(notifier.wait_for(1), ["3 new messages | Erin, Finn"]);
    // Back to idling on the shown Folder, after a resync of it.
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);

    let commands = server.commands();
    assert!(
        commands.contains(&"STATUS \"INBOX\" (UIDNEXT MESSAGES)".to_owned()),
        "{commands:#?}"
    );
    assert_eq!(notifier.notified().len(), 1);
}

// Gmail only predicts `UIDNEXT`, and a `STATUS` just after a delivery may
// still say the old one: the count it gives finds the new mail all the same.
#[test]
fn new_mail_in_the_inbox_notifies_though_its_uidnext_did_not_move() {
    let server = inbox();
    server.add_folder(
        "Work",
        &[],
        vec![message("Carol", "Quarterly plan", "2024-01-15T12:00:00Z")],
    );
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let mut t = idling(
        &server,
        builder(&home, &notifier).env("POSTAL_INBOX_POLL", "1"),
    );
    t.send(Key::Char('f')).unwrap();
    t.send_str("Work").unwrap();
    t.snapshot_after(|s| matches!(&picked(s)[..], [work] if work.starts_with("Work")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Quarterly plan") && !s.contains("Weekly notes"))
        .unwrap();

    server.deliver_ahead_of_uid_next(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    assert_eq!(notifier.wait_for(1), ["Erin | Brand new"]);
    quit(t);
}

// A look that finds the Inbox as the Cache left it resyncs nothing: each
// would read the Inbox anew every poll.
#[test]
fn a_look_at_an_unchanged_inbox_resyncs_nothing() {
    let server = inbox();
    server.add_folder(
        "Work",
        &[],
        vec![message("Carol", "Quarterly plan", "2024-01-15T12:00:00Z")],
    );
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let mut t = idling(
        &server,
        builder(&home, &notifier).env("POSTAL_INBOX_POLL", "1"),
    );
    t.send(Key::Char('f')).unwrap();
    t.send_str("Work").unwrap();
    t.snapshot_after(|s| matches!(&picked(s)[..], [work] if work.starts_with("Work")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Quarterly plan") && !s.contains("Weekly notes"))
        .unwrap();

    server.clear_commands();
    let looks = || {
        let commands = server.commands();
        commands
            .iter()
            .filter(|c| c.starts_with("STATUS \"INBOX\""))
            .count()
    };
    wait_for(|| looks() >= 2);
    quit(t);
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c == "SELECT \"INBOX\""),
        "{commands:#?}"
    );
}

// Mail that came while Postal was closed is found by the first sync, and
// older mail by a Backfill: neither is news.
#[test]
fn the_first_sync_and_a_backfill_notify_of_nothing() {
    let older = (1..=600).map(|n| {
        let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
        message("Sender", &format!("Message {n}"), &date.to_rfc3339()).unread()
    });
    let server = FakeImap::start_left_alone(older.collect());
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let run = || {
        builder(&home, &notifier)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap()
    };

    let mut t = run();
    t.wait_until(|s| s.contains("Message 600")).unwrap();
    // The first sync writes its pages after the first: all 500 before quitting.
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);

    server.deliver(message("Erin", "While closed", "2024-06-01T00:00:00Z").unread());
    let mut t = run();
    t.wait_until(|s| s.contains("While closed")).unwrap();
    wait_for(|| server.commands().iter().filter(|c| *c == "IDLE").count() > 1);
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 501/601 "))
        .unwrap();
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains("Message 1\u{20}")).unwrap();
    last(&server, &notifier, &[]);
    quit(t);
}

// A Folder the server renumbered comes back whole: its old mail, under UIDs
// never seen, is no news.
#[test]
fn an_inbox_cached_anew_notifies_of_nothing() {
    let server = inbox();
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let mut t = idling(&server, builder(&home, &notifier));

    server.fail(Outage::Offline);
    server.renumber(vec![
        message("Bob", "Old but Unread", "2024-01-15T12:00:00Z").unread(),
    ]);
    server.clear_commands();
    server.recover();
    t.wait_until(|s| s.contains("Old but Unread")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    last(&server, &notifier, &[]);
    quit(t);
}

// A terminal known to show `OSC 9` as a desktop notification gets the
// escape, and the OS is left alone.
#[test]
fn a_terminal_that_shows_notifications_gets_its_own_escape() {
    let server = inbox();
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let mut t = idling(
        &server,
        builder(&home, &notifier).env("TERM_PROGRAM", "WezTerm"),
    );

    server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    t.wait_until(|s| s.unsupported().contains("^[]9;Erin: Brand new"))
        .unwrap();
    quit(t);
    assert_eq!(notifier.notified(), Vec::<String>::new());
}

// tmux drops an OSC it is not told to pass on, whatever terminal is
// outside it: inside tmux the OS shows the notification.
#[test]
fn inside_tmux_a_terminal_that_shows_notifications_leaves_them_to_the_os() {
    let server = inbox();
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let t = idling(
        &server,
        builder(&home, &notifier)
            .env("TERM_PROGRAM", "WezTerm")
            .env("TMUX", "/tmp/tmux-501/default,1,0"),
    );

    last(&server, &notifier, &[]);
    quit(t);
}

// Settings changes `notify` in `config.toml`, and the running TUI follows.
#[test]
fn notify_set_in_settings_takes_effect_at_once() {
    let server = inbox();
    let home = home(&server, None);
    let notifier = Notifier::new();
    let mut t = idling(&server, builder(&home, &notifier));
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("Notify")).unwrap();
    // Past the Accounts and Icons tabs.
    t.send(Key::Tab).unwrap();
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| s.contains("unfocused ✓")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("always ✓")).unwrap();
    let config = fs::read_to_string(home.config_path()).unwrap();
    assert!(config.contains("notify = \"always\""), "{config}");
    escape(&mut t, |s| !s.contains("Notify"));

    server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    assert_eq!(notifier.wait_for(1), ["Erin | Brand new"]);
    quit(t);
}

// On macOS Postal.app sends the notification, so it shows Postal's icon,
// and holds what a click runs: this postal, told the terminal and, in
// herdr, the pane Postal runs in.
#[cfg(target_os = "macos")]
#[test]
fn postal_app_notifies_and_holds_what_a_click_runs() {
    use std::os::unix::fs::PermissionsExt;

    let server = inbox();
    let home = home(&server, Some("always"));
    let notifier = Notifier::new();
    let user = tempfile::tempdir().unwrap();
    let app = user
        .path()
        .join("Applications/Postal.app/Contents/MacOS/postal-mailto");
    fs::create_dir_all(app.parent().unwrap()).unwrap();
    let recorded = user.path().join("notify.args");
    fs::write(
        &app,
        format!(
            "#!/bin/sh\nfor a; do printf '%s\\0' \"$a\"; done >> '{}'\n",
            recorded.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).unwrap();
    let t = idling(
        &server,
        builder(&home, &notifier)
            .env("HOME", user.path())
            .env("__CFBundleIdentifier", "com.example.terminal")
            .env("HERDR_SOCKET_PATH", "/tmp/herdr.sock")
            .env("HERDR_WORKSPACE_ID", "w1")
            .env("HERDR_TAB_ID", "w1:t1")
            .env("HERDR_PANE_ID", "w1:p2"),
    );

    server.deliver(message("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    wait_for(|| recorded.exists());
    quit(t);
    let args = fs::read_to_string(&recorded).unwrap();
    let args: Vec<&str> = args.split_terminator('\0').collect();
    assert_eq!(
        args,
        [
            "notify",
            "Erin",
            "Brand new",
            env!("CARGO_BIN_EXE_postal"),
            "bring-forward",
            "--terminal",
            "com.example.terminal",
            "--herdr",
            "/tmp/herdr.sock",
            "w1",
            "w1:t1",
            "w1:p2",
        ]
    );
    assert_eq!(notifier.notified(), Vec::<String>::new());
}

// A click brings the terminal app forward, then has herdr show Postal's
// workspace, tab and pane: the pane alone leaves another workspace showing.
#[test]
fn bring_forward_opens_the_terminal_then_focuses_the_pane_in_herdr() {
    use std::{
        io::{BufRead, BufReader, Write},
        os::unix::{fs::PermissionsExt, net::UnixListener},
    };

    let dir = tempfile::tempdir().unwrap();
    let opened = dir.path().join("open.args");
    let open = dir.path().join("open");
    fs::write(
        &open,
        format!("#!/bin/sh\nprintf '%s ' \"$@\" > '{}'\n", opened.display()),
    )
    .unwrap();
    fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
    let socket = dir.path().join("herdr.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let herdr = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for stream in listener.incoming().take(3) {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            BufReader::new(&stream).read_line(&mut request).unwrap();
            requests.push(request.trim_end().to_owned());
            writeln!(
                stream,
                "{{\"id\":\"postal\",\"result\":{{\"type\":\"ok\"}}}}"
            )
            .unwrap();
        }
        requests
    });

    let home = Home::new("");
    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .env("PATH", ahead(dir.path()))
        .args([
            "bring-forward",
            "--terminal",
            "com.example.terminal",
            "--herdr",
        ])
        .arg(&socket)
        .args(["w1", "w1:t1", "w1:p2"])
        .output()
        .unwrap();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(&opened).unwrap(),
        "-b com.example.terminal "
    );
    assert_eq!(
        herdr.join().unwrap(),
        [
            r#"{"id":"postal","method":"workspace.focus","params":{"workspace_id":"w1"}}"#,
            r#"{"id":"postal","method":"tab.focus","params":{"tab_id":"w1:t1"}}"#,
            r#"{"id":"postal","method":"pane.focus","params":{"pane_id":"w1:p2"}}"#,
        ]
    );
}
