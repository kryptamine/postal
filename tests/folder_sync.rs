//! `postal folder sync` brings the Cache up to the server with no TUI open,
//! sending what the TUI left queued first, and steps aside for a TUI that
//! keeps the Cache live itself. See ADR 0033.

use crate::support;

use std::{
    fs,
    process::Output,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use support::{
    editor::sending,
    fake_body::FakeBody,
    fake_imap::{EMAIL, FakeImap, FakeMessage, Outage},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
};
use termlens::Key;

fn inbox() -> FakeImap {
    FakeImap::start(vec![
        FakeMessage {
            from_address: "ada@example.com",
            ..FakeMessage::new("Ada Lovelace", "Weekly notes", "2024-11-18T09:00:00Z")
        }
        .body(FakeBody::plain("The notes")),
        FakeMessage::new("Bob", "Invoice 1042", "2024-11-16T09:00:00Z")
            .body(FakeBody::plain(INVOICE)),
    ])
}

/// Its last word lies past the Snippet: only the body index finds it.
const INVOICE: &str = "Please pay by Friday. Filler words before it. Filler words before it. \
    Filler words before it. Filler words before it. Filler words before it. \
    Filler words before it. Filler words before it. Filler words before it. \
    Filler words before it. Filler words before it. Filler words before it. \
    Filler words before it. Keep the receipt";

fn home(imap: &FakeImap, smtp: &FakeSmtp) -> Home {
    Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n[smtp]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n[secrets]\nstore = \"file\"\n{}",
        imap.port,
        smtp.port,
        fake_oauth::shared().config()
    ))
}

fn postal(home: &Home, args: &[&str]) -> Output {
    home.command(env!("CARGO_BIN_EXE_postal"))
        .args(args)
        .output()
        .unwrap()
}

/// The `--json` answer to `args`, which succeeded.
fn json(home: &Home, args: &[&str]) -> Vec<Value> {
    let mut args = args.to_vec();
    args.push("--json");
    let output = postal(home, &args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

fn synced(new: usize) -> Value {
    json!([{
        "account": EMAIL.to_lowercase(),
        "folder": "INBOX",
        "new": new,
        "outcome": "synced",
        "error": null,
    }])
}

#[test]
fn a_sync_into_an_empty_cache_brings_the_inbox_with_bodies_to_read_and_search() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    assert_eq!(
        json(&home, &["folder", "sync"]),
        synced(2).as_array().unwrap()[..]
    );

    let listed = json(&home, &["message", "list"]);
    let subjects: Vec<_> = listed.iter().map(|row| &row["subject"]).collect();
    assert_eq!(subjects, ["Weekly notes", "Invoice 1042"]);
    let shown = json(
        &home,
        &["message", "show", listed[1]["message"].as_str().unwrap()],
    );
    assert_eq!(shown[0]["body"], INVOICE);
    // A word of the body alone: the sync indexed it.
    let found = json(&home, &["message", "search", "receipt"]);
    assert_eq!(found[0]["subject"], "Invoice 1042");

    let output = postal(&home, &["folder", "sync"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text, format!("{} INBOX: 0 new\n", EMAIL.to_lowercase()));
}

// The index takes the bodies the sync fetched and stops: more mail than
// that, still unindexed, must not keep it asking for none.
#[test]
fn a_sync_of_more_mail_than_it_bodies_ends() {
    let messages = (0..51)
        .map(|n| {
            let date = format!("2024-11-01T09:{n:02}:00Z");
            FakeMessage::new("Bob", &format!("Note {n}"), &date)
        })
        .collect();
    let (imap, smtp) = (FakeImap::start(messages), FakeSmtp::start());
    let home = home(&imap, &smtp);

    let mut child = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(["folder", "sync"])
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            child.kill().unwrap();
            panic!("the sync never ended");
        }

        std::thread::sleep(Duration::from_millis(50));
    }

    assert!(child.wait().unwrap().success());
}

#[test]
fn a_sync_of_a_stale_cache_brings_what_came_since() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    json(&home, &["folder", "sync"]);
    imap.deliver(
        FakeMessage::new("Carol", "Lunch", "2024-11-19T09:00:00Z")
            .body(FakeBody::plain("Noon at the usual place")),
    );

    assert_eq!(
        json(&home, &["folder", "sync"]),
        synced(1).as_array().unwrap()[..]
    );
    let listed = json(&home, &["message", "list"]);
    assert_eq!(listed[0]["subject"], "Lunch");
    let shown = json(
        &home,
        &["message", "show", listed[0]["message"].as_str().unwrap()],
    );
    assert_eq!(shown[0]["body"], "Noon at the usual place");
}

// What the TUI queued and could not send goes out with no TUI open.
#[test]
fn a_sync_sends_the_message_the_tui_left_in_the_outbox() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    queue(&home, &smtp);

    json(&home, &["folder", "sync"]);
    let received = smtp.received();
    assert_eq!(received.len(), 1);
    assert!(
        received[0].data.contains("Subject: Plans"),
        "{}",
        received[0].data
    );
    assert!(fs::read_dir(home.outbox_dir()).unwrap().next().is_none());
}

// Cut short past the sync's patience, the Send would leave the Message
// claimed, and the next sync would send it again.
#[test]
fn a_sync_past_its_patience_lets_a_send_under_way_finish() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    queue(&home, &smtp);
    smtp.stall(Duration::from_secs(3));

    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(["folder", "sync", "--json"])
        .env("POSTAL_SYNC_PATIENCE", "1")
        .output()
        .unwrap();
    assert_eq!(smtp.received().len(), 1, "{output:?}");

    // Cut after SMTP took it, the sync leaves it marked sent, never to go again.
    smtp.stall(Duration::ZERO);
    json(&home, &["folder", "sync"]);
    assert_eq!(smtp.received().len(), 1);
    assert!(fs::read_dir(home.outbox_dir()).unwrap().next().is_none());
}

/// A Message the TUI queued while SMTP was down, left in the Outbox.
fn queue(home: &Home, smtp: &FakeSmtp) {
    smtp.down();
    let editor = tempfile::tempdir().unwrap();
    let written = editor.path().join("next");
    fs::write(&written, "To: bob@example.com\nSubject: Plans\n\nHi Bob\n").unwrap();
    let mut t = (home.terminal())
        .env("XDG_DATA_HOME", home.xdg_data_home())
        .env("EDITOR", sending(&format!("cp '{}'", written.display())))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Invoice 1042")).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("1 outbox")).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert!(smtp.received().is_empty());
    smtp.up();
}

// Two processes sending one Outbox could send a Message twice.
#[test]
fn a_sync_steps_aside_for_an_open_tui() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("Invoice 1042")).unwrap();

    let rows = json(&home, &["folder", "sync"]);
    assert_eq!(rows[0]["outcome"], "open");
    assert!(rows[0]["new"].is_null());
    let output = postal(&home, &["folder", "sync"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.ends_with(": Postal is open and keeps it live\n"),
        "{text}"
    );

    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

// The Outbox is shared through the data directory alone: a Cache kept
// elsewhere must not let a second process send it.
#[test]
fn a_sync_with_a_cache_of_its_own_still_steps_aside_for_an_open_tui() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("Invoice 1042")).unwrap();

    let elsewhere = tempfile::tempdir().unwrap();
    let output = (home.command(env!("CARGO_BIN_EXE_postal")))
        .env("XDG_CACHE_HOME", elsewhere.path())
        .args(["folder", "sync", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["outcome"], "open");

    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

#[test]
fn a_signed_out_account_fails_the_sync() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    fs::remove_file(home.secret_path()).unwrap();

    let output = postal(&home, &["folder", "sync", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["outcome"], "signed-out");
}

// A server that stops taking the Account's sign-in is a sign-out, which
// only the TUI can answer, not an outage to retry.
#[test]
fn a_refused_sign_in_reports_the_account_signed_out() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    imap.fail(Outage::Revoked);

    let output = postal(&home, &["folder", "sync", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["outcome"], "signed-out");
}

// An agent or a cron job tells an outage from success by the exit code alone.
#[test]
fn a_server_outage_fails_the_sync() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let home = home(&imap, &smtp);
    imap.fail(Outage::Offline);

    let output = postal(&home, &["folder", "sync", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(rows[0]["outcome"], "failed");
}
