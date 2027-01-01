use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Stall},
    home::Home,
    picker::wait_picked,
    quit, wait_for,
};
use termlens::{Color, Key, Screen, Signal, Terminal};

const ITEMS: &str = "(UID FLAGS INTERNALDATE ENVELOPE X-GM-MSGID X-GM-THRID X-GM-LABELS BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM)])";

fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(80, 38)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Runs Postal until the server's rows are on screen, then quits.
fn first_run(home: &Home, server: &FakeImap) {
    let mut t = postal(home);
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    server.forget_last_run();
}

/// UIDs 101 to 104, the third Unread.
fn four_messages() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Alice", "Second newest", "2024-03-02T09:00:00Z"),
        FakeMessage::new("Bob", "Oldest", "2023-12-31T23:59:00Z"),
        FakeMessage::new("Carol", "Newest", "2024-05-10T08:30:00Z").unread(),
        FakeMessage::new("Dave", "Third", "2024-01-15T12:00:00Z"),
    ]
}

fn hint_line(screen: &Screen) -> String {
    screen.row_text(screen.rows() - 1).trim_end().to_owned()
}

/// Whether the card naming `sender` shows the Unread marker; `None` when
/// no card on screen names it.
fn card(screen: &Screen, sender: &str) -> Option<bool> {
    let row = support::card::row_of(screen, sender)?;
    Some(support::card::unread(screen, row))
}

#[test]
fn a_second_run_shows_the_cache_before_the_server_answers() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    server.stall(Stall::Greeting);
    let mut t = postal(&home);
    let screen = t
        .snapshot_after(|s| s.contains("Oldest") && s.contains(" Inbox · 1/4 "))
        .unwrap();
    assert_eq!(card(&screen, "Carol"), Some(true), "{screen}");
    wait_picked(&mut t, "Inbox 1 / 4");
    assert!(server.commands().is_empty(), "{:#?}", server.commands());
    quit(t);
}

#[test]
fn resync_picks_up_new_expunged_and_flag_changed_messages() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    let new =
        server.deliver(FakeMessage::new("Erin", "Brand new", "2024-06-01T00:00:00Z").unread());
    server.expunge(FIRST_UID + 1);
    server.set_seen(FIRST_UID + 2, true);
    server.set_seen(FIRST_UID, false);
    let mut t = postal(&home);
    let screen = t
        .snapshot_after(|s| s.contains("Brand new") && !s.contains("Oldest"))
        .unwrap();
    wait_picked(&mut t, "Inbox 2 / 4");
    quit(t);

    assert_eq!(card(&screen, "Erin"), Some(true), "{screen}");
    assert_eq!(card(&screen, "Carol"), Some(false), "{screen}");
    assert_eq!(card(&screen, "Alice"), Some(true), "{screen}");
    let commands = server.commands();
    for expected in [
        format!("UID FETCH {new}:* {ITEMS}"),
        "UID SEARCH UID 101:*".to_owned(),
        "UID FETCH 101:104 (UID FLAGS) (CHANGEDSINCE 5)".to_owned(),
    ] {
        assert!(commands.contains(&expected), "{expected}: {commands:#?}");
    }
}

// Gmail only predicts `UIDNEXT`, and an open just after a delivery may
// still say the old one: the Message it counts is fetched all the same.
#[test]
fn new_mail_an_open_counts_is_fetched_though_uidnext_did_not_move() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);
    server.deliver_ahead_of_uid_next(FakeMessage::new("Erin", "Just in", "2024-06-01T10:00:00Z"));

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Just in")).unwrap();
    quit(t);
}

#[test]
fn an_unchanged_inbox_is_checked_without_listing_it() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    let t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);

    let commands = server.commands();
    assert!(
        commands.contains(&"UID FETCH 101 UID".to_owned()),
        "{commands:#?}"
    );
    // Equal mod-sequences: no flag changed.
    for skipped in ["CHANGEDSINCE", "UID FETCH 105:*", "FETCH 1:*"] {
        assert!(
            !commands.iter().any(|c| c.contains(skipped)),
            "{skipped}: {commands:#?}"
        );
    }
}

fn forget(home: &Home, uid: u32) {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let forgotten = cache
        .execute("DELETE FROM message WHERE uid = ?1", [uid])
        .unwrap();
    assert_eq!(forgotten, 1);
}

// A Message gone from the server and one missing from the Cache leave the
// counts equal: counted alone, neither would ever be noticed.
#[test]
fn a_message_gone_and_one_missing_at_equal_counts_are_both_put_right() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    forget(&home, FIRST_UID + 2);
    server.expunge(FIRST_UID + 1);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Newest") && !s.contains("Oldest"))
        .unwrap();
    wait_picked(&mut t, "Inbox 1 / 3");
    quit(t);
}

// Without `UIDPLUS` a Message moved away stays behind flagged `\Deleted`:
// taken for one the Cache lacks, it would come back to the list.
#[test]
fn a_missing_message_flagged_deleted_stays_out() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    forget(&home, FIRST_UID + 1);
    forget(&home, FIRST_UID + 2);
    server.flag_deleted(FIRST_UID + 1);
    let mut t = postal(&home);
    let screen = t.snapshot_after(|s| s.contains("Newest")).unwrap();
    quit(t);
    assert!(!screen.contains("Oldest"), "{screen}");
}

// The Cache lacks the `\Deleted` one on purpose: numbered over its rows, the
// expunge would take the Message after the one the server named.
#[test]
fn an_expunge_past_a_message_the_cache_lacks_takes_the_right_one() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    forget(&home, FIRST_UID + 1);
    server.flag_deleted(FIRST_UID + 1);
    let mut t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    server.expunge(FIRST_UID + 2);
    let screen = t.snapshot_after(|s| !s.contains("Newest")).unwrap();
    quit(t);
    assert!(screen.contains("Third"), "{screen}");
}

// The search already leaves the Message out: its `EXPUNGE` read against the
// rows left would take the one after it too.
#[test]
fn an_expunge_told_amid_a_resync_takes_no_other_message() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    server.stall(Stall::Search);
    let mut t = postal(&home);
    wait_for(|| {
        let commands = server.commands();
        commands.iter().any(|c| c.starts_with("UID SEARCH UID"))
    });
    server.expunge(FIRST_UID + 1);
    server.release();
    t.wait_until(|s| !s.contains("Oldest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    server.deliver(FakeMessage::new("Erin", "Just in", "2024-06-01T10:00:00Z"));
    let screen = t.snapshot_after(|s| s.contains("Just in")).unwrap();
    quit(t);
    assert!(screen.contains("Newest"), "{screen}");
}

#[test]
fn an_expunge_older_than_the_cache_takes_no_cached_message() {
    let messages = (0..503)
        .map(|i| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(i);
            FakeMessage::new("Sender", &format!("Message {}", i + 1), &date.to_rfc3339())
        })
        .collect();
    let server = FakeImap::start_left_alone(messages);
    let home = Home::for_server(&server);
    first_run(&home, &server);

    // The Cache holds UIDs 104 to 603; 101 to 103 are older than its window.
    server.expunge(FIRST_UID);
    let t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    assert_eq!(cached(&home), 500);

    server.forget_last_run();
    server.expunge(FIRST_UID + 4);
    let t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    assert!(
        server
            .commands()
            .contains(&"UID SEARCH UID 104:*".to_owned()),
        "{:#?}",
        server.commands()
    );
    assert_eq!(cached(&home), 499);
}

fn cached(home: &Home) -> i64 {
    rusqlite::Connection::open(home.cache_path())
        .unwrap()
        .query_row("SELECT count(*) FROM message", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn flags_are_fetched_in_full_without_condstore() {
    let server = FakeImap::start(four_messages());
    server.without_condstore();
    let home = Home::for_server(&server);
    first_run(&home, &server);

    server.set_seen(FIRST_UID + 2, true);
    let mut t = postal(&home);
    t.wait_until(|s| card(s, "Carol") == Some(false)).unwrap();
    wait_picked(&mut t, "Inbox 4");
    quit(t);
    assert!(
        server
            .commands()
            .contains(&"UID FETCH 101:104 (UID FLAGS)".to_owned()),
        "{:#?}",
        server.commands()
    );
}

#[test]
fn a_uidvalidity_change_keeps_the_old_rows_until_the_refetch() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    server.renumber(vec![FakeMessage::new(
        "Zed",
        "Renumbered",
        "2024-07-01T00:00:00Z",
    )]);
    server.stall(Stall::Fetch);
    let mut t = postal(&home);
    let fetch = format!("FETCH 1:* {ITEMS}");
    wait_for(|| server.commands().contains(&fetch));
    let waiting = t.wait_stable(Duration::from_millis(200)).unwrap();
    assert!(waiting.contains("Newest"), "{waiting}");

    server.release();
    t.wait_until(|s| s.contains("Renumbered") && !s.contains("Newest"))
        .unwrap();
    wait_picked(&mut t, "Inbox 1");
    quit(t);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains("UIDVALIDITY of INBOX changed"), "{log}");

    // The next run resyncs against the new UIDVALIDITY rather than refetching.
    server.clear_commands();
    let t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    assert!(
        !server.commands().contains(&fetch),
        "{:#?}",
        server.commands()
    );
}

#[test]
fn a_corrupt_cache_is_rebuilt() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    fs::create_dir_all(home.cache_path().parent().unwrap()).unwrap();
    fs::write(home.cache_path(), "not a database, just bytes ".repeat(100)).unwrap();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains(" · 1/") && hint_line(s).ends_with("cache rebuilt"))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    quit(t);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains("cache rebuilt"), "{log}");

    // A Cache that opens as it is says nothing.
    let mut t = postal(&home);
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    let screen = t.wait_stable(Duration::from_millis(300)).unwrap();
    assert!(!hint_line(&screen).contains("cache rebuilt"), "{screen}");
    quit(t);

    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let rows: i64 = cache
        .query_row("SELECT count(*) FROM message", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 4);
}

// The check of the whole file costs a start 0.8 s at 80 MB, so only a
// session that did not end in order is followed by it.
#[test]
fn a_cache_damaged_under_a_killed_session_is_checked_and_rebuilt() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);
    first_run(&home, &server);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(!log.contains("checking the Cache"), "{log}");

    let mut t = postal(&home);
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.signal(Signal::Kill).unwrap();
    t.wait_exit().unwrap();
    // The schema's pages stay, so only the check finds the damage.
    damage(&home, "message");

    let mut t = postal(&home);
    t.wait_until(|s| s.contains(" · 1/") && hint_line(s).ends_with("cache rebuilt"))
        .unwrap();
    quit(t);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains("checking the Cache"), "{log}");
}

/// Overwrites the root page of `table` in the closed Cache with garbage.
fn damage(home: &Home, table: &str) {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let (root, size): (usize, usize) = cache
        .query_row(
            "SELECT rootpage, (SELECT page_size FROM pragma_page_size) \
             FROM sqlite_master WHERE name = ?1",
            [table],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    drop(cache);
    let mut bytes = fs::read(home.cache_path()).unwrap();
    bytes[(root - 1) * size..root * size].fill(0xff);
    fs::write(home.cache_path(), bytes).unwrap();
}

#[test]
fn a_schema_from_before_migrations_is_rebuilt() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    fs::create_dir_all(home.cache_path().parent().unwrap()).unwrap();
    let old = rusqlite::Connection::open(home.cache_path()).unwrap();
    old.execute_batch("CREATE TABLE rows (x); PRAGMA user_version = 17;")
        .unwrap();
    drop(old);
    first_run(&home, &server);

    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains("cache rebuilt: schema 17"), "{log}");
}

#[test]
fn a_newer_schema_exits_before_the_tui_and_is_left_alone() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    fs::create_dir_all(home.cache_path().parent().unwrap()).unwrap();
    let newer = rusqlite::Connection::open(home.cache_path()).unwrap();
    newer
        .execute_batch("CREATE TABLE future (x); PRAGMA user_version = 99;")
        .unwrap();
    drop(newer);
    let before = fs::read(home.cache_path()).unwrap();

    let output = home.command(env!("CARGO_BIN_EXE_postal")).output().unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    let dir = home.xdg_cache_home().join("postal");
    let expected = format!(
        "Cache was written by a newer Postal (schema 99 > 39). Upgrade Postal or delete {}.",
        dir.display()
    );
    assert!(stderr.contains(&expected), "{stderr}");
    assert_eq!(fs::read(home.cache_path()).unwrap(), before);
    assert!(server.commands().is_empty(), "{:#?}", server.commands());
}

fn set_mode(dir: &Path, mode: u32) {
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
}

// Losing the Cache directory mid-session must not end Postal or freeze the
// Message List: new mail and its body still show.
#[test]
fn a_read_only_cache_directory_mid_session_keeps_the_ui_working() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Newest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));

    let dir = home.cache_path().parent().unwrap().to_owned();
    set_mode(&dir, 0o555);
    server.deliver(
        FakeMessage::new("Erin", "Brand new", "2024-06-01T00:00:00Z")
            .body(FakeBody::plain("Fresh body")),
    );
    t.wait_until(|s| s.contains("Brand new")).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| s.contains(" 1/5 ") && preview(s).contains("Fresh body"))
        .unwrap();
    set_mode(&dir, 0o755);
    quit(t);
}

/// The Preview's text at 80 columns, 33 rows: the rows below the list.
fn preview(screen: &Screen) -> String {
    (15..screen.rows() - 1)
        .map(|row| screen.row_text(row))
        .collect()
}

fn toast_is_red(screen: &Screen, text: &str) -> bool {
    let line = hint_line(screen);
    let Some((before, _)) = line.split_once(text) else {
        return false;
    };

    let column = u16::try_from(before.chars().count()).unwrap();
    screen
        .cell(screen.rows() - 1, column)
        .is_some_and(|cell| cell.style().fg == Color::Indexed(1))
}

// A write the disk refuses moves the Cache into memory: the session goes on
// with new mail, and the failure is told once, not on every write.
#[test]
fn a_failed_cache_write_keeps_the_session_in_memory_and_is_toasted_once() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);

    // No file may outgrow the Cache as it is; SQLite reads EFBIG as a full disk.
    let blocks = fs::metadata(home.cache_path()).unwrap().len() / 512 + 1;
    let mut t = home
        .terminal()
        .size(80, 38)
        .args([
            "-c",
            &format!("trap '' XFSZ; ulimit -f {blocks}; exec \"$0\""),
        ])
        .arg(env!("CARGO_BIN_EXE_postal"))
        .spawn("/bin/sh")
        .unwrap();
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    let in_memory = || {
        fs::read_to_string(home.log_path())
            .is_ok_and(|log| log.contains("keeping the Cache in memory"))
    };
    // The newest scroll off the top, so the count says each one arrived.
    let mut listed = 4;
    while !in_memory() {
        assert!(listed < 200, "no write was refused");
        server.deliver(FakeMessage::new("Erin", "More", "2024-06-01T00:00:00Z"));
        listed += 1;
        t.wait_until(|s| s.contains(&format!("/{listed} ")))
            .unwrap();
    }

    let screen = t
        .snapshot_after(|s| hint_line(s).ends_with("cache write failed"))
        .unwrap();
    assert!(toast_is_red(&screen, "cache write failed"), "{screen}");
    t.wait_until(|s| !hint_line(s).contains("cache write failed"))
        .unwrap();
    server.deliver(FakeMessage::new(
        "Finn",
        "Newer still",
        "2024-07-01T00:00:00Z",
    ));
    t.wait_until(|s| s.contains(&format!("/{} ", listed + 1)))
        .unwrap();
    let screen = t.wait_stable(Duration::from_millis(300)).unwrap();
    assert!(
        !hint_line(&screen).contains("cache write failed"),
        "{screen}"
    );
    quit(t);

    let log = fs::read_to_string(home.log_path()).unwrap();
    let failures = log.lines().filter(|l| l.contains("cache write failed"));
    assert_eq!(failures.count(), 1, "{log}");
}

// Moved into memory by a writer that held the lock a while, the session
// would lose at its end every Delete, Undo and flag change it made.
#[test]
fn a_cache_write_another_writer_blocks_fails_alone_and_the_session_stays_on_disk() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = settled(&home, &server);

    let lock = rusqlite::Connection::open(home.cache_path()).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    server.deliver(FakeMessage::new(
        "Erin",
        "Brand new",
        "2024-06-01T00:00:00Z",
    ));
    wait_for(|| {
        fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains("database is locked"))
    });
    lock.execute_batch("ROLLBACK").unwrap();
    t.wait_until(|s| s.contains("Brand new")).unwrap();
    server.deliver(FakeMessage::new(
        "Finn",
        "Newer still",
        "2024-07-01T00:00:00Z",
    ));
    t.wait_until(|s| s.contains("Newer still")).unwrap();
    quit(t);

    let on_disk: i64 = lock
        .query_row("SELECT count(*) FROM message", [], |row| row.get(0))
        .unwrap();
    assert_eq!(on_disk, 6);
    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(!log.contains("keeping the Cache in memory"), "{log}");
}

/// Postal on a synced Inbox, done writing for now.
fn settled(home: &Home, server: &FakeImap) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains("Newest")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    // The body fetch and the Dwell write too; one a test's lock caught would
    // wait out SQLite's busy timeout.
    t.wait_until(|s| card(s, "Carol") == Some(false) && !preview(s).contains("Loading…"))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c.contains("STORE")));
    t
}

// A Cache that fails to open for a reason not its own holds the moves and
// flag changes the server has not had yet: deleting it would lose them.
#[test]
fn a_cache_that_fails_to_open_for_its_mode_is_left_alone() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);
    let before = fs::read(home.cache_path()).unwrap();

    set_mode(&home.cache_path(), 0o000);
    let output = home.command(env!("CARGO_BIN_EXE_postal")).output().unwrap();
    set_mode(&home.cache_path(), 0o644);

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("cache: "), "{stderr}");
    assert_eq!(fs::read(home.cache_path()).unwrap(), before);
}

// A corrupt Cache that cannot be deleted whole is no Cache to rebuild over:
// the error is the deletion's, not what SQLite makes of what is left.
#[test]
fn a_corrupt_cache_that_cannot_be_deleted_says_why() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let dir = home.cache_path().parent().unwrap().to_owned();
    fs::create_dir_all(dir.join("cache.sqlite3-shm/held")).unwrap();
    fs::write(home.cache_path(), "not a database, just bytes ".repeat(100)).unwrap();

    let output = home.command(env!("CARGO_BIN_EXE_postal")).output().unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("(os error "), "{stderr}");
}

// A read the Cache fails in answer to a key must not end Postal: the error
// is toasted and the screen stays usable.
#[test]
fn a_failed_cache_read_is_toasted_and_the_session_goes_on() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    first_run(&home, &server);
    damage(&home, "message_text_data");

    // Synced mail would write to the damaged index before the Search.
    server.stall(Stall::Greeting);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains(" Inbox · 1/4 ")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("old").unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).ends_with("cache error"))
        .unwrap();
    assert!(toast_is_red(&screen, "cache error"), "{screen}");
    escape(&mut t, |s| !hint_line(s).contains("/old"));
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains(" Inbox · 2/4 ")).unwrap();
    quit(t);

    let log = fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains("malformed"), "{log}");
}
