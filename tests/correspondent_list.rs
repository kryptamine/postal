//! `postal correspondent list` prints every Correspondent the Cache knows,
//! ranked, for an editor to complete a Draft's recipients from: learnt
//! from synced mail, the Folder with the Sent role, every envelope of All
//! Mail or else the Inbox, and the Outbox. It only reads the Cache a TUI
//! synced. See ADR 0016 and ADR 0017.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Output};

use serde_json::Value;
use support::{
    editor::sending,
    fake_imap::{APP_PASSWORD, EMAIL, FakeImap, FakeMessage},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
    picker::{picked, picker},
    quit, wait_for,
};
use tempfile::TempDir;
use termlens::{Key, Terminal};

const SENT: &str = "[Gmail]/Sent Mail";
const ALL_MAIL: &str = "[Gmail]/All Mail";

/// The second Account, at iCloud.
const OTHER: &str = "me@icloud.example";

fn server(port: u16) -> String {
    format!("host = \"127.0.0.1\"\nport = {port}\ntls = false\n")
}

fn home(imap: &FakeImap, smtp: &FakeSmtp) -> Home {
    Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\n{}\n[smtp]\n{}\n[secrets]\nstore = \"file\"\n{}",
        server(imap.port),
        server(smtp.port),
        fake_oauth::shared().config()
    ))
}

/// The TUI, with `$EDITOR` copying `draft` over each Draft and sending it.
fn postal(home: &Home, draft: &str) -> (Terminal, TempDir) {
    let editor = tempfile::tempdir().unwrap();
    let next = editor.path().join("next");
    fs::write(&next, draft).unwrap();
    let t = home
        .terminal()
        .size(100, 30)
        .env("EDITOR", sending(&format!("cp '{}'", next.display())))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    (t, editor)
}

fn list(home: &Home, args: &[&str]) -> Output {
    home.command(env!("CARGO_BIN_EXE_postal"))
        .args(["correspondent", "list"])
        .args(args)
        .output()
        .unwrap()
}

/// The `--json` answer to `args`, as `(address, name, written)` best first.
fn listed(home: &Home, args: &[&str]) -> Vec<(String, Option<String>, bool)> {
    let mut args = args.to_vec();
    args.push("--json");
    let output = list(home, &args);
    assert!(output.status.success(), "{output:?}");
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    rows.iter()
        .map(|row| {
            (
                row["address"].as_str().unwrap().to_owned(),
                row["name"].as_str().map(str::to_owned),
                row["written"].as_bool().unwrap(),
            )
        })
        .collect()
}

fn from(name: &'static str, address: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage {
        from_address: address,
        ..FakeMessage::new(name, subject, date)
    }
}

fn log_says(home: &Home, text: &str) -> bool {
    fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(text))
}

/// Every address `postal correspondent list` answers, best first.
fn addresses(home: &Home) -> Vec<String> {
    listed(home, &[]).into_iter().map(|(a, _, _)| a).collect()
}

#[test]
fn whom_the_account_wrote_to_in_sent_ranks_first_and_no_one_unanswerable_is_listed() {
    let imap = FakeImap::start(vec![
        from(
            "Petra Svoboda",
            "petra@example.com",
            "Notes",
            "2024-11-18T09:00:00Z",
        ),
        from(
            "GitHub",
            "noreply@github.com",
            "Build",
            "2024-11-17T09:00:00Z",
        ),
        FakeMessage::new("Me", "Self", "2024-11-16T09:00:00Z").sent_by_me(),
    ]);
    let sent = FakeMessage::new("Me", "Plans", "2024-01-02T09:00:00Z")
        .sent_by_me()
        .to("Petr Novak", "petr@example.com")
        .cc("ada@example.com", "ada@example.com")
        .message_id("<plans@example.com>");
    imap.add_folder(SENT, &["\\Sent"], vec![sent]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Notes")).unwrap();
    // The pass over Sent waits for the fetch connection to go quiet.
    wait_for(|| log_says(&home, &format!("from 1 Messages of {SENT}")));

    // A TUI open on the same Cache is no obstacle.
    let rows = listed(&home, &[]);
    quit(t);
    assert_eq!(
        rows,
        [
            ("ada@example.com".to_owned(), None, true),
            (
                "petr@example.com".to_owned(),
                Some("Petr Novak".to_owned()),
                true
            ),
            (
                "petra@example.com".to_owned(),
                Some("Petra Svoboda".to_owned()),
                false
            ),
        ]
    );

    let table = String::from_utf8(list(&home, &[]).stdout).unwrap();
    assert_eq!(
        table,
        "ada@example.com\nPetr Novak <petr@example.com>\nPetra Svoboda <petra@example.com>\n"
    );
}

#[test]
fn whom_a_send_went_to_is_listed_at_once() {
    let imap = FakeImap::start(vec![from(
        "Ada Lovelace",
        "ada@example.com",
        "Notes",
        "2024-11-18T09:00:00Z",
    )]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(
        &home,
        "To: Зоя Петрова <zoya@example.com>\nSubject: Hi\n\nHello\n",
    );
    t.wait_until(|s| s.contains("Notes")).unwrap();
    t.send(Key::Char('c')).unwrap();
    wait_for(|| smtp.received().len() == 1);
    wait_for(|| log_says(&home, "SMTP accepted"));
    quit(t);

    let rows = listed(&home, &[]);
    assert_eq!(
        rows[0],
        (
            "zoya@example.com".to_owned(),
            Some("Зоя Петрова".to_owned()),
            true
        )
    );
}

/// One Account at a Gmail-like server holding `first`, the other at an
/// iCloud-like one holding `second`, synced until `shown` shows.
fn two(first: Vec<FakeMessage>, second: Vec<FakeMessage>, shown: [&str; 2]) -> Home {
    let first = FakeImap::start(first);
    let second = FakeImap::start(second);
    second.as_icloud();
    let smtp = FakeSmtp::start();
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\n{}\n[smtp]\n{}\n[secrets]\nstore = \"file\"\n{}\n\
         [[account]]\nemail = \"{OTHER}\"\nprovider = \"icloud\"\n\n\
         [account.imap]\n{}\n[account.smtp]\n{}",
        server(first.port),
        server(smtp.port),
        fake_oauth::shared().config(),
        server(second.port),
        server(smtp.port),
    ));
    let secret = home.secret_path_of(OTHER);
    fs::write(&secret, format!("{APP_PASSWORD}\n")).unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| shown.iter().all(|row| s.contains(row)))
        .unwrap();
    quit(t);
    home
}

#[test]
fn a_drafts_account_ranks_its_correspondents_first() {
    let alice = from(
        "Alice",
        "alice@example.com",
        "Alpha",
        "2024-11-18T09:00:00Z",
    );
    let bob = from("Bob", "bob@example.com", "Bravo", "2024-11-17T09:00:00Z");
    let home = two(vec![alice], vec![bob], ["Alpha", "Bravo"]);

    let addresses = |args: &[&str]| -> Vec<String> {
        listed(&home, args).into_iter().map(|(a, _, _)| a).collect()
    };

    assert_eq!(addresses(&[]), ["alice@example.com", "bob@example.com"]);
    assert_eq!(
        addresses(&["--account", OTHER]),
        ["bob@example.com", "alice@example.com"]
    );

    // A Draft names its Account in the notes beside it.
    let drafts = home.drafts_dir();
    fs::create_dir_all(&drafts).unwrap();
    let draft: PathBuf = drafts.join("1.eml");
    fs::write(&draft, "To: \nSubject: \n\n").unwrap();
    fs::write(
        drafts.join("1.json"),
        format!("{{\"account\":\"{OTHER}\"}}"),
    )
    .unwrap();
    assert_eq!(
        addresses(&["--draft", draft.to_str().unwrap()]),
        ["bob@example.com", "alice@example.com"]
    );

    // With several Accounts, the table names the one that knows each.
    let table = String::from_utf8(list(&home, &[]).stdout).unwrap();
    assert!(
        table.starts_with(&format!("Alice <alice@example.com>  {EMAIL}\n")),
        "{table}"
    );
}

// A Draft of an Account no longer set up favours none: each Correspondent
// is named by the Account that knows them best, a tie by the first address.
#[test]
fn a_draft_of_a_gone_account_names_the_account_that_knows_each_best() {
    let at = "2024-11-17T09:00:00Z";
    let bob = |subject| from("Bob", "bob@example.com", subject, at);
    let carol = |subject| from("Carol", "carol@example.com", subject, at);
    let first = vec![bob("Alpha"), carol("Carols first")];
    let second = vec![bob("Bravo"), bob("Charlie"), carol("Carols second")];
    let home = two(first, second, ["Alpha", "Charlie"]);
    let drafts = home.drafts_dir();
    fs::create_dir_all(&drafts).unwrap();
    let draft = drafts.join("1.eml");
    fs::write(&draft, "To: \nSubject: \n\n").unwrap();
    fs::write(drafts.join("1.json"), "{\"account\":\"gone@example.com\"}").unwrap();

    let output = list(&home, &["--draft", draft.to_str().unwrap(), "--json"]);
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    let account = |address: &str| {
        let row = rows.iter().find(|row| row["address"] == address).unwrap();
        row["account"].as_str().unwrap().to_owned()
    };
    assert_eq!(account("bob@example.com"), OTHER);
    assert_eq!(account("carol@example.com"), EMAIL);
}

// A Correspondent's weight halves every 90 days: two old messages count
// for less than one of yesterday.
#[test]
fn a_recent_correspondent_ranks_above_one_seen_more_long_ago() {
    let now = chrono::Utc::now();
    let ago = |days: i64| {
        (now - chrono::Duration::days(days)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
    };
    let imap = FakeImap::start(vec![
        from("Bob", "bob@example.com", "Old one", &ago(181)),
        from("Bob", "bob@example.com", "Old two", &ago(181)),
        from("Alice", "alice@example.com", "Recent", &ago(1)),
    ]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Old two")).unwrap();
    quit(t);

    assert_eq!(addresses(&home), ["alice@example.com", "bob@example.com"]);
}

#[test]
fn without_a_cache_it_fails_and_creates_nothing() {
    let (imap, smtp) = (FakeImap::start(Vec::new()), FakeSmtp::start());
    let home = home(&imap, &smtp);
    let output = list(&home, &["--json"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(stderr, "postal: Cache not ready: run `postal` once\n");
    assert!(!home.cache_path().exists());
    // The TUI's log is left alone.
    assert!(!home.log_path().exists());
    assert_eq!(imap.commands(), Vec::<String>::new());
}

#[test]
fn mail_in_sent_from_an_alias_counts_as_written_and_the_alias_is_no_one() {
    let imap = FakeImap::start(vec![from(
        "Ivan Petrov",
        "ivan@example.com",
        "Notes",
        "2024-11-18T09:00:00Z",
    )]);
    let sent = from("Me", "alias@example.com", "Plans", "2024-01-02T09:00:00Z")
        .to("Ivan Petrov", "ivan@example.com")
        .message_id("<plans@example.com>");
    imap.add_folder(SENT, &["\\Sent"], vec![sent]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Notes")).unwrap();
    wait_for(|| log_says(&home, &format!("from 1 Messages of {SENT}")));
    quit(t);

    assert_eq!(
        listed(&home, &[]),
        [(
            "ivan@example.com".to_owned(),
            Some("Ivan Petrov".to_owned()),
            true
        )]
    );
}

// The pass keeps how far it read Sent: the next run reads only what came
// since, not the newest thousand again.
#[test]
fn the_next_run_reads_only_what_arrived_in_sent_since() {
    let imap = FakeImap::start(vec![from(
        "Ivan Petrov",
        "ivan@example.com",
        "Notes",
        "2024-11-18T09:00:00Z",
    )]);
    let sent = FakeMessage::new("Me", "Plans", "2024-01-02T09:00:00Z")
        .sent_by_me()
        .to("Petr Novak", "petr@example.com");
    imap.add_folder(SENT, &["\\Sent"], vec![sent]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Notes")).unwrap();
    wait_for(|| log_says(&home, &format!("from 1 Messages of {SENT}")));
    quit(t);

    let later = FakeMessage::new("Me", "Later", "2024-01-03T09:00:00Z")
        .sent_by_me()
        .to("Olga Smirnova", "olga@example.com");
    imap.deliver_to(SENT, later);
    // Each run starts its own log.
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Notes")).unwrap();
    wait_for(|| log_says(&home, &format!("Messages of {SENT}")));
    quit(t);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains(&format!("from 1 Messages of {SENT}")), "{log}");
}

// The rows of Sent are fetched, not only its envelopes read: its sender is
// the Account under another address, never a Correspondent.
#[test]
fn showing_sent_learns_no_alias_as_a_correspondent() {
    let imap = FakeImap::start(vec![from(
        "Ivan Petrov",
        "ivan@example.com",
        "Notes",
        "2024-11-18T09:00:00Z",
    )]);
    let sent = from("Me", "alias@example.com", "Plans", "2024-01-02T09:00:00Z")
        .to("Ivan Petrov", "ivan@example.com")
        .message_id("<plans@example.com>");
    imap.add_folder(SENT, &["\\Sent"], vec![sent]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Notes")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| s.contains("Sent")).unwrap();
    t.send_str("sent").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Plans")).unwrap();
    quit(t);

    assert_eq!(
        listed(&home, &[]),
        [(
            "ivan@example.com".to_owned(),
            Some("Ivan Petrov".to_owned()),
            true
        )]
    );
}

/// Opens the TUI on `home` until the pass over Sent logs reading `count`.
fn sent_read(home: &Home, count: usize) {
    let (mut t, _editor) = postal(home, "");
    t.wait_until(|s| s.contains("Notes")).unwrap();
    wait_for(|| log_says(home, &format!("from {count} Messages of {SENT}")));
    quit(t);
}

fn sent_to(subject: &str, address: &'static str) -> FakeMessage {
    FakeMessage::new("Me", subject, "2024-01-02T09:00:00Z")
        .sent_by_me()
        .to("Them", address)
}

// Each connection reads Sent on from the last UID read, and from its
// newest again once a new UIDVALIDITY renumbered it.
#[test]
fn the_pass_over_sent_reads_on_where_it_stopped_until_renumbered() {
    let imap = FakeImap::start(vec![from(
        "Ivan Petrov",
        "ivan@example.com",
        "Notes",
        "2024-11-18T09:00:00Z",
    )]);
    imap.add_folder(SENT, &["\\Sent"], vec![sent_to("One", "one@example.com")]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    sent_read(&home, 1);

    imap.deliver_to(SENT, sent_to("Two", "two@example.com"));
    sent_read(&home, 1);

    let renumbered = ["a", "b", "c"].map(|n| sent_to(n, "three@example.com"));
    imap.renumber_folder(SENT, renumbered.into());
    sent_read(&home, 3);
}

#[test]
fn reading_a_thread_learns_whom_all_mail_holds_in_it() {
    let imap = FakeImap::start(vec![
        from("Bob", "bob@example.com", "Trip", "2024-03-03T09:00:00Z").in_thread(0),
    ]);
    // Dora's answer sits under a label never shown.
    imap.add_folder(
        "Work",
        &[],
        vec![
            from(
                "Dora",
                "dora@example.com",
                "Re: Trip",
                "2024-03-04T09:00:00Z",
            )
            .in_thread(0),
        ],
    );
    imap.add_all_mail("[Gmail]/All Mail");
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Trip")).unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| log_says(&home, "holds 2 Messages in All Mail"));
    quit(t);

    assert_eq!(addresses(&home), ["dora@example.com", "bob@example.com"]);
}

#[test]
fn every_message_in_all_mail_is_learnt_and_then_only_what_arrives() {
    let imap = FakeImap::start(vec![from(
        "Bob",
        "bob@example.com",
        "Trip",
        "2024-03-03T09:00:00Z",
    )]);
    // Never shown: Dora's label is learnt from All Mail, and Trash, which
    // All Mail leaves out, is not.
    let dora = from("Dora", "dora@example.com", "Plans", "2024-03-01T09:00:00Z");
    imap.add_folder("Work", &[], vec![dora]);
    let tom = from("Tom", "tom@example.com", "Junk", "2024-03-02T09:00:00Z");
    imap.add_folder("[Gmail]/Trash", &["\\Trash"], vec![tom]);
    imap.add_all_mail(ALL_MAIL);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Trip")).unwrap();
    wait_for(|| log_says(&home, &format!("read every envelope of {ALL_MAIL}")));
    quit(t);
    assert_eq!(addresses(&home), ["bob@example.com", "dora@example.com"]);

    let erin = from("Erin", "erin@example.com", "Later", "2024-03-04T09:00:00Z");
    imap.deliver_to("Work", erin);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Trip")).unwrap();
    // The second connection reads past the last UID the first one read.
    wait_for(|| log_says(&home, &format!("from 1 Messages of {ALL_MAIL}")));
    quit(t);
    assert_eq!(
        addresses(&home),
        ["erin@example.com", "bob@example.com", "dora@example.com"]
    );
}

// A batch that reaches Message 1 ends the walk: a step after it would
// only ask for envelopes below the first.
#[test]
fn all_mail_of_exactly_one_batch_is_read_in_one_step() {
    let mail = (1..=100)
        .map(|n| {
            from(
                "Bob",
                "bob@example.com",
                &format!("Note {n}"),
                "2024-03-03T09:00:00Z",
            )
        })
        .collect();
    let imap = FakeImap::start(mail);
    imap.add_all_mail(ALL_MAIL);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Note 100")).unwrap();
    wait_for(|| log_says(&home, &format!("read every envelope of {ALL_MAIL}")));
    quit(t);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(
        !log.contains(&format!("from 0 Messages of {ALL_MAIL}")),
        "{log}"
    );
}

// A Message is known by its `Message-ID`: a copy in another Folder is the
// same Message, which must not count twice towards its sender's rank.
#[test]
fn a_message_in_two_folders_counts_once() {
    let at = "2024-03-03T09:00:00Z";
    let note = |id| from("Ann", "ann@example.com", "Note", at).message_id(id);
    let imap = FakeImap::start(vec![
        note("<note@example.com>"),
        from("Bob", "bob@example.com", "One", at).message_id("<one@example.com>"),
        from("Bob", "bob@example.com", "Two", at).message_id("<two@example.com>"),
    ]);
    imap.without_gmail();
    // Under another UID there, after Carl's.
    let carl = from("Carl", "carl@example.com", "Hi", at).message_id("<hi@example.com>");
    imap.add_folder("Archive", &[], vec![carl, note("<note@example.com>")]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Two")).unwrap();
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    t.send_str("archive").unwrap();
    t.wait_until(|s| {
        picker(s).first().is_some_and(|q| q.ends_with("archive")) && !picked(s).is_empty()
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Carl")).unwrap();
    quit(t);

    assert_eq!(
        addresses(&home),
        ["bob@example.com", "ann@example.com", "carl@example.com"]
    );
}

#[test]
fn off_gmail_the_inbox_is_learnt_past_the_cached_window() {
    let olga = from("Olga", "olga@example.com", "Oldest", "2023-01-01T09:00:00Z");
    let newer = (0..800).map(|day| {
        let date = "2024-01-01T09:00:00Z"
            .parse::<chrono::DateTime<chrono::Utc>>()
            .unwrap()
            + chrono::Duration::days(day);
        FakeMessage::new("Newer", "Newer", &date.to_rfc3339())
    });
    let imap = FakeImap::start(std::iter::once(olga).chain(newer).collect());
    imap.as_icloud();
    let smtp = FakeSmtp::start();
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\nprovider = \"icloud\"\n\n[imap]\n{}\n[smtp]\n{}\n\
         [secrets]\nstore = \"file\"\n",
        server(imap.port),
        server(smtp.port),
    ));
    fs::write(home.secret_path(), format!("{APP_PASSWORD}\n")).unwrap();
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Newer")).unwrap();
    wait_for(|| log_says(&home, "read every envelope of INBOX"));
    quit(t);
    assert!(addresses(&home).contains(&"olga@example.com".to_owned()));
    // The pass itself reads below the window, not only the walk of the Inbox.
    assert!(log_says(&home, "from 100 Messages of INBOX"));
}

// A new UIDVALIDITY makes the UIDs the pass read meaningless: it starts over.
#[test]
fn the_envelope_pass_starts_over_in_a_renumbered_inbox() {
    let bob = || from("Bob", "bob@example.com", "Trip", "2024-03-03T09:00:00Z");
    let dora = from("Dora", "dora@example.com", "Plans", "2024-03-01T09:00:00Z");
    let imap = FakeImap::start(vec![dora, bob()]);
    let smtp = FakeSmtp::start();
    let home = home(&imap, &smtp);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Trip")).unwrap();
    wait_for(|| log_says(&home, "read every envelope of INBOX"));
    quit(t);

    imap.renumber(vec![bob()]);
    let (mut t, _editor) = postal(&home, "");
    t.wait_until(|s| s.contains("Trip")).unwrap();
    wait_for(|| log_says(&home, "read every envelope of INBOX"));
    quit(t);
}
