//! `postal attachment save` fetches one attachment on a connection of its
//! own and writes it to a file, reading the Cache and changing nothing in
//! it or on the server. See ADR 0047.

use crate::support;

use std::{fs, path::Path, process::Output};

use serde_json::{Value, json};
use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Stall},
    home::Home,
};
use termlens::Key;

/// A photo's content as the fake sends it, `AAECAwQF`, decoded.
const PHOTO: [u8; 6] = [0, 1, 2, 3, 4, 5];

fn contract() -> FakeMessage {
    let body = FakeBody::multipart(
        "mixed",
        vec![
            FakeBody::plain("See the files."),
            FakeBody::file("application", "pdf")
                .lines(2)
                .disposition_param("filename", "report.pdf"),
            FakeBody::file("image", "jpeg").disposition_param("filename", "../photo.jpg"),
        ],
    );
    FakeMessage::new("Ada", "Contract", "2024-11-18T09:00:00Z").body(body)
}

fn lunch() -> FakeMessage {
    FakeMessage::new("Bob", "Lunch", "2024-11-17T09:00:00Z").body(FakeBody::plain("Noon?"))
}

fn postal(home: &Home, args: &[&str]) -> Output {
    home.command(env!("CARGO_BIN_EXE_postal"))
        .args(args)
        .env("POSTAL_SYNC_PATIENCE", "2")
        .output()
        .unwrap()
}

fn json(home: &Home, args: &[&str]) -> Vec<Value> {
    let mut args = args.to_vec();
    args.push("--json");
    let output = postal(home, &args);
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The ID of the newest Message, the Cache synced without a TUI.
fn synced(home: &Home) -> String {
    json(home, &["folder", "sync"]);
    let listed = json(home, &["message", "list"]);
    listed[0]["message"].as_str().unwrap().to_owned()
}

fn save(home: &Home, message: &str, number: &str, dir: &Path) -> Output {
    let dir = dir.to_str().unwrap();
    postal(home, &["attachment", "save", message, number, "--dir", dir])
}

/// What a save that wrote nothing says on stderr.
fn refused(home: &Home, message: &str, number: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let output = save(home, message, number, dir.path());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    String::from_utf8(output.stderr)
        .unwrap()
        .trim_end()
        .to_owned()
}

#[test]
fn an_attachment_a_listing_numbers_is_saved_under_a_name_kept_in_the_directory() {
    let server = FakeImap::start(vec![lunch(), contract()]);
    let home = Home::for_server(&server);
    let id = synced(&home);

    let numbered = json!([
        { "number": 1, "name": "report.pdf", "size": 114 },
        { "number": 2, "name": "../photo.jpg", "size": 6 },
    ]);
    let shown = json(&home, &["message", "show", &id]);
    assert_eq!(shown[0]["attachments"], numbered);
    let thread = shown[0]["thread"].as_str().unwrap();
    assert_eq!(
        json(&home, &["thread", "show", thread])[0]["attachments"],
        numbered
    );
    let lines = format!(
        "Attachment 1 of {id}: report.pdf (114 bytes)\n\
         Attachment 2 of {id}: ../photo.jpg (6 bytes)\n\nSee the files.\n"
    );
    for command in [["message", "show", &id], ["thread", "show", thread]] {
        let text = String::from_utf8(postal(&home, &command).stdout).unwrap();
        assert!(text.ends_with(&lines), "{text}");
    }

    server.set_seen(FIRST_UID + 1, false);
    server.clear_commands();
    let dir = tempfile::tempdir().unwrap();
    let photo = dir.path().join("_photo.jpg");
    let output = save(&home, &id, "2", dir.path());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", photo.display())
    );
    assert_eq!(fs::read(&photo).unwrap(), PHOTO);

    // A second save keeps the first file, which the user may have changed.
    fs::write(&photo, "changed").unwrap();
    let path = dir.path().to_str().unwrap();
    let again = json(&home, &["attachment", "save", &id, "2", "--dir", path]);
    let numbered = dir.path().join("_photo (1).jpg");
    assert_eq!(
        again[0],
        json!({
            "message": id,
            "number": 2,
            "name": "../photo.jpg",
            "size": 6,
            "path": numbered,
        })
    );
    assert_eq!(fs::read(numbered).unwrap(), PHOTO);
    assert_eq!(fs::read(&photo).unwrap(), b"changed");

    // The Folder is opened read-only, so nothing marks the Message read.
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.contains("SELECT")),
        "{commands:#?}"
    );
    assert!(!server.seen("INBOX", FIRST_UID + 1));
}

#[test]
fn without_a_directory_it_goes_where_the_tui_saves() {
    let server = FakeImap::start(vec![contract()]);
    let home = Home::for_server(&server);
    let id = synced(&home);
    let downloads = tempfile::tempdir().unwrap();
    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(["attachment", "save", &id, "1"])
        .env("XDG_DOWNLOAD_DIR", downloads.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read(downloads.path().join("report.pdf")).unwrap(),
        [0; 114]
    );
}

#[test]
fn an_attachment_not_there_is_refused_before_connecting() {
    let server = FakeImap::start(vec![contract()]);
    let home = Home::for_server(&server);
    let id = synced(&home);
    server.clear_commands();

    for number in ["0", "3"] {
        assert_eq!(
            refused(&home, &id, number),
            format!("postal: {id} has no attachment {number}")
        );
    }

    let (account, _) = id.split_at(5);
    let unknown = format!("{account}0000000000000");
    assert_eq!(
        refused(&home, &unknown, "1"),
        format!("postal: the Cache holds no Message {unknown}")
    );
    assert_eq!(server.commands(), Vec::<String>::new());
}

// The UID cached names another Message once the Folder is renumbered: its
// file would come under the wrong name.
#[test]
fn a_message_moved_on_since_the_sync_gives_no_file() {
    let server = FakeImap::start(vec![lunch(), contract()]);
    let home = Home::for_server(&server);
    let id = synced(&home);

    server.expunge(FIRST_UID + 1);
    assert_eq!(
        refused(&home, &id, "1"),
        "postal: the server no longer has it"
    );
    server.renumber(vec![contract(), contract()]);
    assert_eq!(
        refused(&home, &id, "1"),
        "postal: the server renumbered its Folder"
    );
}

#[test]
fn a_folder_gone_since_the_sync_gives_no_file() {
    let server = FakeImap::start(vec![]);
    server.add_folder("Work", &[], vec![contract()]);
    let home = Home::for_server(&server);
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    let mut listed: Vec<Value> = Vec::new();
    // The TUI's background pass brings it: no sync names an unlisted Folder.
    support::wait_for(|| {
        let output = postal(&home, &["message", "search", "contract", "--json"]);
        listed = serde_json::from_slice(&output.stdout).unwrap_or_default();
        listed.len() == 1
    });
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    server.remove_folder("Work");
    let id = listed[0]["message"].as_str().unwrap();
    assert_eq!(refused(&home, id, "1"), "postal: its Folder is gone");
}

#[test]
fn a_fetch_that_cannot_end_says_why() {
    let server = FakeImap::start(vec![contract()]);
    let home = Home::for_server(&server);
    let id = synced(&home);

    server.stall(Stall::Fetch);
    assert_eq!(refused(&home, &id, "1"), "postal: timed out after 2 s");
    server.release();

    let signed_out = format!(
        "postal: {}: signed out; open Postal to sign in",
        support::fake_imap::EMAIL.to_lowercase()
    );
    // An outage passes by itself: it must not send the user to sign in.
    server.fail(Outage::Bye);
    let outage = refused(&home, &id, "1");
    assert!(!outage.contains("signed out"), "{outage}");
    server.recover();
    server.fail(Outage::Revoked);
    assert_eq!(refused(&home, &id, "1"), signed_out);
    server.recover();
    fs::remove_file(home.secret_path()).unwrap();
    assert_eq!(refused(&home, &id, "1"), signed_out);
}

// A Reading brings a Message of another Folder with its Thread, and with no
// UID: a listing numbers its files, so the refusal must not call it unknown.
#[test]
fn a_message_known_only_from_its_thread_says_its_folder_is_to_come() {
    let server = FakeImap::start(vec![lunch().in_thread(0)]);
    server.add_folder("Archive", &[], vec![contract().in_thread(0)]);
    server.add_all_mail("[Gmail]/All Mail");
    let home = Home::for_server(&server);
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("Noon?")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("/2 ") && s.contains("Ada"))
        .unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    // As it is until the background pass has cached the other Folders.
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache
        .execute("DELETE FROM message WHERE mailbox <> 'INBOX'", [])
        .unwrap();
    drop(cache);

    let listed = json(&home, &["message", "list"]);
    let thread = json(
        &home,
        &["thread", "show", listed[0]["thread"].as_str().unwrap()],
    );
    let filed = thread
        .iter()
        .find(|row| row["subject"] == "Contract")
        .unwrap();
    assert_eq!(filed["attachments"][0]["name"], "report.pdf");
    let id = filed["message"].as_str().unwrap();
    assert_eq!(
        refused(&home, id, "1"),
        format!(
            "postal: {id} is known only from its Thread: \
             an open Postal has yet to fetch its Folder"
        )
    );
}
