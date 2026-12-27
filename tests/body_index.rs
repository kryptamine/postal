//! Every cached Message's body joins the search index in the background,
//! so a word past the Snippet finds it, offline too.

use crate::support;

use std::{process::Output, time::Duration};

use serde_json::Value;
use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Refusal, Stall},
    home::Home,
    log_says,
    picker::{picked, picker, show, show_until, wait_picked},
    postal,
    screen::{hint_line, list},
    search::{above, quit, wait_selected},
    wait_for,
};
use termlens::{Key, Terminal};

/// Longer than a Snippet, so a word after it is in the body alone.
fn past_the_snippet(word: &str) -> String {
    format!(
        "{} {word} at the end",
        "Filler words before it. ".repeat(12)
    )
}

/// `count` Messages a minute apart, the newest last, so the List shows UID
/// `FIRST_UID + count - 1` first; Message `n` says `wordnx` past its Snippet,
/// a word no other one starts with.
fn messages(count: u32) -> Vec<FakeMessage> {
    (0..count)
        .map(|n| {
            let date = format!("2024-03-01T{:02}:{:02}:00Z", n / 60, n % 60);
            FakeMessage::new("Sender", &format!("Subject {n}"), &date)
                .body(FakeBody::plain(&past_the_snippet(&format!("word{n}x"))))
        })
        .collect()
}

fn command(home: &Home, args: &[&str]) -> Output {
    home.command(env!("CARGO_BIN_EXE_postal"))
        .args(args)
        .output()
        .unwrap()
}

/// The subjects `postal message search` finds for `query`.
fn found(home: &Home, query: &str) -> Vec<String> {
    let output = command(home, &["message", "search", query, "--json"]);
    assert!(output.status.success(), "{output:?}");
    let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    rows.iter()
        .map(|row| row["subject"].as_str().unwrap().to_owned())
        .collect()
}

fn idling(server: &FakeImap) -> bool {
    server.commands().iter().any(|c| c == "IDLE")
}

/// A fetch of the body pass: a text part, cut at its index length.
fn indexing(command: &str) -> bool {
    command.contains("<0.32768>")
}

fn started(server: &FakeImap, home: &Home) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains("Subject")).unwrap();
    wait_for(|| idling(server));
    t
}

#[test]
fn a_word_only_in_a_body_is_found_and_stays_found_offline() {
    let server = FakeImap::start(messages(3));
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);

    wait_for(|| found(&home, "word1x") == ["Subject 1"]);
    t.send(Key::Char('/')).unwrap();
    t.send_str("word2x").unwrap();
    // The List shows every Subject until the Search narrows it.
    t.wait_until(|s| {
        hint_line(s).contains("/word2x")
            && list(s).contains("Subject 2")
            && !list(s).contains("Subject 1")
    })
    .unwrap();
    quit(t);

    // The CLI reads the Cache alone, as an offline Postal does.
    drop(server);
    assert_eq!(found(&home, "word0x"), ["Subject 0"]);
}

#[test]
fn mail_arriving_after_the_pass_is_indexed_too() {
    let server = FakeImap::start(messages(2));
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| found(&home, "word0x") == ["Subject 0"]);
    // Every pass is done by then: the body pass rests until new rows wake it.
    wait_for(|| log_says(&home, "read every envelope of INBOX"));

    // More than a few batches: the pass wakes for them all, rather than
    // taking one batch at each recheck.
    for n in 0..80 {
        let date = format!("2024-04-01T{:02}:{:02}:00Z", 9 + n / 60, n % 60);
        server.deliver(
            FakeMessage::new("Sender", &format!("Late {n}"), &date)
                .body(FakeBody::plain(&past_the_snippet(&format!("late{n}x")))),
        );
    }

    wait_for(|| found(&home, "late0x") == ["Late 0"]);
    quit(t);
}

// Too far from the selection for the Preview to fetch it: a pass that asks
// before the Folder shows the Message would index it without its body.
#[test]
fn mail_the_preview_never_fetches_is_indexed_with_its_body() {
    let server = FakeImap::start(messages(30));
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);
    wait_for(|| found(&home, "word0x") == ["Subject 0"]);
    // The last pass to open the Inbox anew, which would show it the Message.
    wait_for(|| log_says(&home, "read every envelope of INBOX"));
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains(" 30/30 ")).unwrap();

    let body = FakeBody::plain(&past_the_snippet("latecomer"));
    server.deliver(FakeMessage::new("Sender", "Late", "2024-03-02T00:00:00Z").body(body));
    wait_for(|| log_says(&home, "indexed 1 bodies of INBOX"));
    assert_eq!(found(&home, "latecomer"), ["Late"]);
    quit(t);
}

#[test]
fn an_expunged_message_leaves_the_index() {
    let server = FakeImap::start(messages(2));
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| found(&home, "word0x") == ["Subject 0"]);

    server.expunge(FIRST_UID);
    wait_for(|| found(&home, "word0x").is_empty());
    quit(t);
}

/// The body pass gives way between batches: a Preview asked for while one
/// is on the wire goes before the next.
#[test]
fn a_preview_waits_on_one_batch_at_most() {
    const COUNT: u32 = 200;
    let server = FakeImap::start(messages(COUNT));
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);

    server.stall(Stall::Part);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));
    let held = server.commands().iter().rposition(|c| indexing(c)).unwrap();
    for _ in 0..12 {
        t.send(Key::Char('j')).unwrap();
    }

    // Row 12 from the top, newest first.
    let selected = FIRST_UID + COUNT - 1 - 12;
    server.release();
    t.wait_until(|s| s.contains("word187x")).unwrap();
    let commands = server.commands();
    let preview = commands
        .iter()
        .position(|c| c.starts_with(&format!("UID FETCH {selected} ")))
        .unwrap_or_else(|| panic!("{commands:#?}"));
    assert!(
        !commands[held + 1..preview].iter().any(|c| indexing(c)),
        "{commands:#?}"
    );
    quit(t);
}

fn plans() -> FakeMessage {
    FakeMessage::new("Ada", "Engine plans", "2024-02-01T09:00:00Z")
        .body(FakeBody::plain(&past_the_snippet("difference")))
}

#[test]
fn a_message_in_a_folder_never_opened_is_found_then_shown() {
    let server = FakeImap::start(messages(1));
    server.add_folder("Projects", &[], vec![plans()]);
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);

    wait_for(|| found(&home, "difference") == ["Engine plans"]);
    t.send(Key::Char('/')).unwrap();
    t.send_str("difference").unwrap();
    wait_selected(&mut t, "Engine plans");
    // Its body comes from the Folder it is in.
    t.wait_until(|s| s.contains("difference at the end"))
        .unwrap();
    quit(t);
}

// The Picker's count of a Folder walked whole is newer than its rows, which
// only a resync brings up to it: the index must not wait on that Message.
#[test]
fn a_folder_counted_after_its_walk_leaves_the_index_whole() {
    let server = FakeImap::start(messages(1));
    server.add_folder("Projects", &[], vec![plans()]);
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);
    wait_for(|| found(&home, "difference") == ["Engine plans"]);

    server.deliver_to(
        "Projects",
        FakeMessage::new("Ada", "Later plans", "2024-02-02T09:00:00Z"),
    );
    wait_picked(&mut t, "Projects 2");
    quit(t);

    server.forget_last_run();
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Subject")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("zeppelin").unwrap();
    // The walk lists the Folders, then counts how far the index is.
    wait_for(|| server.commands().iter().any(|c| c.starts_with("LIST")));
    let screen = t.wait_stable(Duration::from_secs(1)).unwrap();
    assert!(hint_line(&screen).contains("/zeppelin"), "{screen}");
    assert!(!hint_line(&screen).contains("index"), "{screen}");
    quit(t);
}

// The first sync and a Backfill fetch the newest 500; the rest of the
// Folder comes in the background.
#[test]
fn a_message_past_the_newest_page_is_found() {
    let server = FakeImap::start(messages(600));
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| found(&home, "word3x") == ["Subject 3"]);
    quit(t);
}

// On the first sync the pass leaves the Inbox to the sync connection and
// takes another Folder a page at a time, so a Preview waits on one page.
#[test]
fn the_pass_leaves_the_inbox_to_the_first_sync() {
    let server = FakeImap::start(messages(3));
    let projects = (0..150).map(|n| {
        let date = format!("2024-02-01T{:02}:{:02}:00Z", n / 60, n % 60);
        FakeMessage::new("Ada", &format!("Plan {n}"), &date)
    });
    server.add_folder("Projects", &[], projects.collect());
    server.stall(Stall::Sequence);
    let home = Home::for_server(&server);
    let t = postal(&home);

    // The newest 100 of 150, while the Inbox's first fetch is still held.
    wait_for(|| {
        server
            .commands()
            .iter()
            .any(|c| c.starts_with("FETCH 51:*"))
    });
    let commands = server.commands();
    let first_fetches = commands.iter().filter(|c| c.starts_with("FETCH 1:*"));
    assert_eq!(first_fetches.count(), 1, "{commands:#?}");
    server.release();
    quit(t);
}

/// `count` Messages a minute apart from `subject` 0 up, the newest last.
fn dated(subject: &str, count: u32) -> Vec<FakeMessage> {
    (0..count)
        .map(|n| {
            let date = format!("2024-02-01T{:02}:{:02}:00Z", n / 60, n % 60);
            FakeMessage::new("Eve", &format!("{subject} {n}"), &date)
        })
        .collect()
}

/// How many Threads of `folder` the Cache holds; none before it is listed.
fn cached(home: &Home, folder: &str) -> usize {
    let args = [
        "message", "list", "--folder", folder, "--limit", "500", "--json",
    ];
    let output = command(home, &args);
    if !output.status.success() {
        return 0;
    }

    serde_json::from_slice::<Vec<Value>>(&output.stdout)
        .unwrap()
        .len()
}

// A Search counts and lists what Trash and Spam hold, so a Message there
// older than the newest page must be found too; they come after the rest,
// which a Search reads first.
#[test]
fn trash_and_spam_come_whole_after_every_other_folder() {
    let server = FakeImap::start(messages(1));
    server.add_folder("Trash", &["\\Trash"], dated("Binned", 150));
    server.add_folder("Spam", &["\\Junk"], dated("Junk", 150));
    server.add_folder("Projects", &[], dated("Plan", 150));
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| cached(&home, "Trash") == 150 && cached(&home, "Spam") == 150);
    // The oldest of Trash, a page below its newest.
    assert_eq!(found(&home, "\"Binned 0\""), ["Binned 0"]);
    quit(t);

    // The page below the newest is asked for by the UID above it.
    let commands = server.commands();
    let below = format!("UID FETCH {} UID", FIRST_UID + 50);
    let older = |folder: &str| {
        let examined = format!("EXAMINE \"{folder}\"");
        let paged = |pair: &[String]| pair[0] == examined && pair[1] == below;
        commands.windows(2).position(paged).unwrap()
    };
    assert!(older("Projects") < older("Trash"), "{commands:#?}");
    assert!(older("Projects") < older("Spam"), "{commands:#?}");
}

// A Folder the server refuses to fetch from leaves the walk, rather than
// being asked again forever ahead of the Folders after it.
#[test]
fn a_refused_folder_is_left_out_of_the_walk() {
    let server = FakeImap::start(messages(1));
    server.add_folder("Archive", &[], dated("Old", 1));
    server.add_folder("Projects", &[], dated("Plan", 150));
    server.refuse(Refusal::FetchIn("Archive"));
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| cached(&home, "Projects") == 150);
    quit(t);
}

// All Mail holds every label's Messages: a label gets its newest page for a
// first open, and the rest is not downloaded twice.
#[test]
fn on_gmail_all_mail_alone_is_walked() {
    let server = FakeImap::start(messages(1));
    server.add_folder("Projects", &[], dated("Plan", 150));
    server.add_all_mail("[Gmail]/All Mail");
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| cached(&home, "[Gmail]/All Mail") == 151);
    quit(t);
    assert_eq!(cached(&home, "Projects"), 100);
}

// A Folder opened in the first minute must not wait on the body pass: every
// Folder's newest page comes before the first batch of bodies.
#[test]
fn every_folders_newest_page_comes_before_the_body_pass() {
    let server = FakeImap::start(messages(3));
    for name in ["Alpha", "Beta", "Gamma"] {
        server.add_folder(name, &[], dated(name, 2));
    }

    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| found(&home, "word0x") == ["Subject 0"]);
    quit(t);

    let commands = server.commands();
    let first_batch = commands.iter().position(|c| indexing(c)).unwrap();
    for name in ["Alpha", "Beta", "Gamma"] {
        let examined = commands
            .iter()
            .position(|c| c.starts_with("EXAMINE") && c.contains(name))
            .unwrap_or_else(|| panic!("{name}: {commands:#?}"));
        assert!(examined < first_batch, "{name}: {commands:#?}");
    }
}

// The pass fetched it before it was ever shown: no answer from the server
// is waited on to list it.
#[test]
fn a_folder_never_opened_shows_its_newest_mail_at_once() {
    let server = FakeImap::start(messages(1));
    server.add_folder("Trash", &["\\Trash"], dated("Binned", 3));
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);
    wait_for(|| cached(&home, "Trash") == 3);

    server.stall(Stall::Fetch);
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    t.send_str("trash").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|r| r.starts_with("Trash")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| list(s).contains("Binned 2")).unwrap();
    server.release();
    quit(t);
}

// Outside Gmail UIDs start over in each Folder, and two may have one
// UIDVALIDITY: neither body is indexed under the other's Message.
#[test]
fn folders_sharing_a_uidvalidity_keep_their_own_bodies() {
    let server = FakeImap::start(vec![
        FakeMessage::new("Sender", "Inbox one", "2024-03-01T09:00:00Z")
            .body(FakeBody::plain(&past_the_snippet("alphaword"))),
    ]);
    server.without_gmail();
    server.add_folder(
        "Projects",
        &[],
        vec![
            FakeMessage::new("Sender", "Projects one", "2024-02-01T09:00:00Z")
                .body(FakeBody::plain(&past_the_snippet("betaword"))),
        ],
    );
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| found(&home, "betaword") == ["Projects one"]);
    assert_eq!(found(&home, "alphaword"), ["Inbox one"]);
    quit(t);
}

#[test]
fn a_match_in_a_body_alone_comes_after_one_on_the_card() {
    let server = FakeImap::start(vec![
        FakeMessage::new("Sender", "Lunch", "2024-03-02T09:00:00Z")
            .body(FakeBody::plain(&past_the_snippet("zeppelinword"))),
        FakeMessage::new("Sender", "Zeppelinword plans", "2024-03-01T09:00:00Z")
            .body(FakeBody::plain("Nothing else")),
    ]);
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);
    wait_for(|| found(&home, "zeppelinword").len() == 2);

    t.send(Key::Char('/')).unwrap();
    t.send_str("zeppelinword").unwrap();
    // Before the Search the newer Lunch is on top.
    t.wait_until(|s| {
        hint_line(s).contains("/zeppelinword") && above(s, "Zeppelinword plans", "Lunch")
    })
    .unwrap();
    quit(t);
}

// An uppercase letter makes the match on the card case-sensitive; a match
// in the body alone, which the card does not show, still counts.
#[test]
fn an_uppercase_query_still_finds_a_match_in_a_body_alone() {
    let server = FakeImap::start(vec![
        FakeMessage::new("Sender", "Lunch", "2024-03-02T09:00:00Z")
            .body(FakeBody::plain(&past_the_snippet("zeppelinword"))),
    ]);
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);
    wait_for(|| found(&home, "zeppelinword") == ["Lunch"]);

    t.send(Key::Char('/')).unwrap();
    t.send_str("Zeppelinword").unwrap();
    t.wait_until(|s| {
        s.row_text(s.rows() - 1).contains("/Zeppelinword") && list(s).contains("Lunch")
    })
    .unwrap();
    quit(t);
}

#[test]
fn new_mail_arrives_by_idle_during_the_body_pass() {
    let server = FakeImap::start(messages(100));
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);

    server.stall(Stall::Index);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));
    server.deliver(FakeMessage::new("Sender", "Late", "2024-04-01T09:00:00Z"));
    t.wait_until(|s| list(s).contains("Late")).unwrap();
    server.release();
    quit(t);
}

// A word not found yet may only be waiting for its body, or its Message.
#[test]
fn the_hint_line_shows_how_far_the_index_is_while_a_search_is_open() {
    let server = FakeImap::start(messages(600));
    let filed = FakeMessage::new("Ada", "Filed", "2024-01-01T09:00:00Z");
    server.add_folder("Archive", &[], vec![filed]);
    let home = Home::for_server(&server);
    // The index is counted after Archive's newest page, while the Inbox's
    // oldest 100 are held on the server.
    server.stall(Stall::Oldest);
    let mut t = started(&server, &home);

    server.also_stall(Stall::Part);
    t.send(Key::Char('/')).unwrap();
    t.send_str("zeppelin").unwrap();
    // The 100 past the newest page count before they are cached.
    let screen = t
        .snapshot_after(|s| {
            let hint = hint_line(s);
            hint.contains("/zeppelin") && hint.contains(" of 601)")
        })
        .unwrap();
    let hint = hint_line(&screen);
    let (percent, indexed) = hint
        .split_once("/zeppelin  search index ")
        .and_then(|(_, rest)| rest.split_once("% ("))
        .and_then(|(percent, rest)| Some((percent, rest.split_once(" of ")?.0)))
        .unwrap_or_else(|| panic!("{screen}"));
    let indexed: usize = indexed.replace(',', "").parse().unwrap();
    // Rounded down, so 100 shows only once every body is in.
    assert_eq!(percent, (indexed * 100 / 601).to_string(), "{screen}");

    server.release();
    t.wait_until(|s| hint_line(s).contains("/zeppelin") && !hint_line(s).contains("index"))
        .unwrap();
    quit(t);
}

// Gmail refuses every body once the day's download is spent: asking again
// at once would only spend the next day's sooner.
#[test]
fn a_spent_download_quota_rests_the_body_pass() {
    let server = FakeImap::start(messages(3));
    let home = Home::for_server(&server);
    server.stall(Stall::Index);
    let t = started(&server, &home);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));

    server.refuse(Refusal::OverQuota);
    server.release();
    wait_for(|| log_says(&home, "indexing bodies of INBOX was refused"));
    // Spare work steps a second apart: room for a pass that does not rest
    // to ask again. The rest itself lasts a day.
    std::thread::sleep(Duration::from_secs(3));
    // Neither a Message at a time nor after a reconnect.
    let commands = server.commands();
    let asked: Vec<_> = commands.iter().filter(|c| indexing(c)).collect();
    let once: std::collections::HashSet<_> = asked.iter().collect();
    assert_eq!(asked.len(), once.len(), "{commands:#?}");
    quit(t);
}

/// The body fetches that ask for `uid` alone.
fn asked_alone(server: &FakeImap, uid: u32) -> usize {
    let alone = format!("UID FETCH {uid} ");
    server
        .commands()
        .iter()
        .filter(|c| indexing(c) && c.starts_with(&alone))
        .count()
}

// A Message the server cannot serve is asked again alone, once, and costs
// its batch nothing.
#[test]
fn a_refused_body_leaves_the_rest_of_its_batch_indexed() {
    let server = FakeImap::start(messages(3));
    server.refuse_body(FIRST_UID + 1);
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| found(&home, "word0x") == ["Subject 0"]);
    wait_for(|| found(&home, "word2x") == ["Subject 2"]);
    quit(t);
    assert_eq!(
        asked_alone(&server, FIRST_UID + 1),
        1,
        "{:#?}",
        server.commands()
    );
    assert_eq!(found(&home, "word1x"), Vec::<String>::new());
}

// A batch of one is refused once, not once more alone.
#[test]
fn a_lone_refused_body_is_asked_for_once() {
    let server = FakeImap::start(messages(1));
    server.refuse_body(FIRST_UID);
    let home = Home::for_server(&server);
    let t = started(&server, &home);

    wait_for(|| asked_alone(&server, FIRST_UID) > 0);
    std::thread::sleep(Duration::from_millis(300));
    quit(t);
    assert_eq!(
        asked_alone(&server, FIRST_UID),
        1,
        "{:#?}",
        server.commands()
    );
}

// The quota can run out while a refused batch is asked again a Message at
// a time; that rests the pass as well, rather than indexing the rest empty.
#[test]
fn a_spent_quota_met_asking_alone_rests_the_body_pass() {
    let server = FakeImap::start(messages(3));
    let home = Home::for_server(&server);
    server.stall(Stall::Index);
    let t = started(&server, &home);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));

    server.refuse_body(FIRST_UID + 1);
    server.refuse(Refusal::OverQuota);
    server.release();
    wait_for(|| log_says(&home, "indexing bodies of INBOX was refused"));
    quit(t);
}

// An outage is not a refusal: the bodies are fetched after the reconnect
// rather than indexed empty or rested for a day.
#[test]
fn a_body_pass_cut_by_an_outage_indexes_after_the_reconnect() {
    let server = FakeImap::start(messages(3));
    let home = Home::for_server(&server);
    server.stall(Stall::Index);
    let t = started(&server, &home);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));

    server.fail(Outage::Offline);
    server.release();
    server.recover();
    wait_for(|| found(&home, "word0x") == ["Subject 0"]);
    quit(t);
}

fn newer() -> FakeMessage {
    FakeMessage::new("Ada", "Newer", "2024-04-01T09:00:00Z")
        .body(FakeBody::plain(&past_the_snippet("newerword")))
}

// The newest body is asked for first: in a Folder that no longer opens it
// must not hold back every other Folder's. The Folder may open again, so the
// next connection asks for it.
#[test]
fn a_folder_that_does_not_open_leaves_the_others_indexed() {
    let server = FakeImap::start(messages(1));
    server.without_gmail();
    server.add_folder("Projects", &[], vec![newer()]);
    server.stall(Stall::Index);
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| cached(&home, "Projects") == 1);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));

    server.fail(Outage::Offline);
    server.remove_folder("Projects");
    server.release();
    server.recover();
    wait_for(|| found(&home, "word0x") == ["Subject 0"]);

    server.add_folder("Projects", &[], vec![newer()]);
    server.fail(Outage::Offline);
    server.recover();
    // The idle fetch connection finds itself cut only once it has work.
    wait_for(|| server.commands().iter().filter(|c| *c == "IDLE").count() == 3);
    server.deliver(FakeMessage::new("Bob", "Work", "2024-05-01T09:00:00Z"));
    wait_for(|| found(&home, "newerword") == ["Newer"]);
    quit(t);
}

// Its open Folder still renumbered after a refusal, the fetch connection must
// not ask for it again at once: it goes on, and the next connection asks.
#[test]
fn a_refused_refetch_waits_for_the_next_connection() {
    let server = FakeImap::start(messages(1));
    server.without_gmail();
    server.add_folder("Projects", &[], vec![newer()]);
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| found(&home, "newerword") == ["Newer"]);
    quit(t);

    let stranger = FakeMessage::new("Yan", "Stranger", "2024-05-01T09:00:00Z");
    let stranger = stranger.body(FakeBody::plain(&past_the_snippet("strangerword")));
    server.renumber_folder("Projects", vec![stranger]);
    server.refuse(Refusal::FetchIn("Projects"));
    let t = started(&server, &home);
    let log = || std::fs::read_to_string(home.log_path()).unwrap();
    wait_for(|| log().contains("refetching Projects was refused"));
    let deliver = |subject: &str, word: &str| {
        let later = FakeMessage::new("Ada", subject, "2024-06-01T09:00:00Z");
        server.deliver(later.body(FakeBody::plain(&past_the_snippet(word))));
    };
    deliver("Later", "laterword");
    wait_for(|| found(&home, "laterword") == ["Later"]);
    assert_eq!(log().matches("refetching Projects was refused").count(), 1);

    server.accept();
    server.fail(Outage::Offline);
    server.recover();
    // The idle fetch connection finds itself cut only once it has work.
    deliver("Last", "lastword");
    wait_for(|| found(&home, "strangerword") == ["Stranger"]);
    quit(t);
}

// Each waits on its own: neither another Folder cached anew meanwhile nor the
// first of them, on the next connection, takes the rest off the list.
#[test]
fn every_refused_refetch_comes_on_the_next_connection() {
    let mail = |subject: &str, word: &str| {
        FakeMessage::new("Ada", subject, "2024-05-01T09:00:00Z")
            .body(FakeBody::plain(&past_the_snippet(word)))
    };
    let server = FakeImap::start(messages(1));
    server.without_gmail();
    let folders = ["Plans", "Projects", "Work"];
    for folder in folders {
        server.add_folder(folder, &[], vec![mail(folder, &format!("old{folder}"))]);
    }

    let home = Home::for_server(&server);
    let t = started(&server, &home);
    for folder in folders {
        wait_for(|| found(&home, &format!("old{folder}")) == [folder]);
    }

    quit(t);

    for folder in folders {
        server.renumber_folder(folder, vec![mail(folder, &format!("new{folder}"))]);
    }

    server.refuse(Refusal::FetchIn("Plans"));
    server.also_refuse(Refusal::FetchIn("Projects"));
    let t = started(&server, &home);
    wait_for(|| log_says(&home, "refetching Plans was refused"));
    wait_for(|| log_says(&home, "refetching Projects was refused"));
    wait_for(|| found(&home, "newWork") == ["Work"]);

    server.accept();
    server.fail(Outage::Offline);
    server.recover();
    // The idle fetch connection finds itself cut only once it has work.
    server.deliver(mail("Later", "laterword"));
    wait_for(|| found(&home, "newPlans") == ["Plans"]);
    wait_for(|| found(&home, "newProjects") == ["Projects"]);
    quit(t);
}

// Opened meanwhile, the Folder is cached anew already: the next connection
// has nothing left to fetch of it.
#[test]
fn a_refused_refetch_another_connection_made_is_not_made_again() {
    let mail = |subject: &str, word: &str| {
        FakeMessage::new("Ada", subject, "2024-05-01T09:00:00Z")
            .body(FakeBody::plain(&past_the_snippet(word)))
    };
    let server = FakeImap::start(messages(1));
    server.without_gmail();
    server.add_folder("Projects", &[], vec![mail("Plans", "oldword")]);
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| found(&home, "oldword") == ["Plans"]);
    quit(t);

    server.renumber_folder("Projects", vec![mail("Stranger", "newword")]);
    server.refuse(Refusal::FetchIn("Projects"));
    let mut t = started(&server, &home);
    wait_for(|| log_says(&home, "refetching Projects was refused"));
    server.accept();
    show_until(&mut t, "projects", "Projects", "Stranger");
    wait_for(|| found(&home, "newword") == ["Stranger"]);
    show_until(&mut t, "inbox", "Inbox", "Subject 0");

    server.fail(Outage::Offline);
    server.clear_commands();
    server.recover();
    // The idle fetch connection finds itself cut only once it has work.
    server.deliver(mail("Later", "laterword"));
    wait_for(|| found(&home, "laterword") == ["Later"]);
    quit(t);
    let commands = server.commands();
    let examined = commands.iter().any(|c| c == "EXAMINE \"Projects\"");
    assert!(!examined, "{commands:#?}");
}

// The body pass itself may find the Folder renumbered: passed over then, it
// is indexed once cached anew, with no reconnect between.
#[test]
fn a_folder_the_body_pass_finds_renumbered_is_indexed_once_cached_anew() {
    let mail = |subject: &str, word: &str, day: u32| {
        FakeMessage::new("Ada", subject, &format!("2024-05-0{day}T09:00:00Z"))
            .body(FakeBody::plain(&past_the_snippet(word)))
    };
    // The newest body is asked for first: the Inbox's, then Projects'.
    let server = FakeImap::start(vec![mail("Subject", "inboxword", 2)]);
    server.without_gmail();
    server.add_folder("Projects", &[], vec![mail("Plans", "plansword", 1)]);
    server.stall(Stall::Index);
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| cached(&home, "Projects") == 1);
    wait_for(|| server.commands().iter().any(|c| indexing(c)));

    server.renumber_folder("Projects", vec![mail("Stranger", "strangerword", 1)]);
    server.release();
    wait_for(|| found(&home, "strangerword") == ["Stranger"]);
    quit(t);
    let signed_in = |c: &&String| c.starts_with("AUTHENTICATE");
    assert_eq!(server.commands().iter().filter(signed_in).count(), 2);
}

// Passed over for its UIDs, a renumbered Folder comes back into the walk and
// the index once it is cached anew, whole, though the first try is cut short.
#[test]
fn a_renumbered_folder_is_cached_and_indexed_anew() {
    let server = FakeImap::start(messages(1));
    server.without_gmail();
    server.add_folder("Projects", &[], vec![newer()]);
    let home = Home::for_server(&server);
    let t = started(&server, &home);
    wait_for(|| found(&home, "newerword") == ["Newer"]);
    quit(t);

    let strangers = (0..150).map(|n| {
        FakeMessage::new("Yan", &format!("Stranger {n}"), "2024-05-01T09:00:00Z")
            .body(FakeBody::plain(&past_the_snippet(&format!("stranger{n}x"))))
    });
    server.renumber_folder("Projects", strangers.collect());
    server.clear_commands();
    server.stall(Stall::Examined);
    let t = started(&server, &home);
    wait_for(|| {
        server
            .commands()
            .iter()
            .any(|c| c.starts_with("FETCH 51:*"))
    });
    server.fail(Outage::Offline);
    server.release();
    server.recover();
    wait_for(|| cached(&home, "Projects") == 150);
    wait_for(|| found(&home, "stranger0x") == ["Stranger 0"]);
    wait_for(|| found(&home, "stranger149x") == ["Stranger 149"]);
    assert_eq!(found(&home, "newerword"), Vec::<String>::new());
    quit(t);
}

// Opened, a renumbered Folder is cached anew by the sync connection, its
// newest 500 alone, while the fetch connection has another Folder open.
#[test]
fn a_folder_the_sync_connection_cached_anew_is_walked_again() {
    let server = FakeImap::start(messages(1));
    server.without_gmail();
    server.add_folder("Projects", &[], vec![newer()]);
    let home = Home::for_server(&server);
    let mut t = started(&server, &home);
    wait_for(|| found(&home, "newerword") == ["Newer"]);
    // Its Preview cached too, the fetch connection has no reason to open it.
    show_until(&mut t, "projects", "Projects", "newerword");
    quit(t);

    // The Folder pass finds Projects whole, and leaves it for the Inbox.
    server.forget_last_run();
    let mut t = started(&server, &home);
    wait_for(|| {
        server
            .commands()
            .iter()
            .any(|c| c == "EXAMINE \"Projects\"")
    });
    let later = FakeMessage::new("Ada", "Later", "2024-06-01T09:00:00Z");
    server.deliver(later.body(FakeBody::plain(&past_the_snippet("laterword"))));
    wait_for(|| found(&home, "laterword") == ["Later"]);

    server.renumber_folder("Projects", messages(700));
    show(&mut t, "projects");
    wait_for(|| found(&home, "word1x") == ["Subject 1"]);
    quit(t);
}
