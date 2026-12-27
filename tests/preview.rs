use crate::support;

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Stall},
    home::Home,
    picker::{show, show_until},
    quit,
    screen::hint_line,
    search::wait_selected,
    wait_for,
};
use termlens::{Key, Screen, Terminal};

/// What a plain Message's body is fetched by: its header and its one part.
const BODY: &str = "(UID BODY.PEEK[HEADER] BODY.PEEK[1])";

fn postal(home: &Home, cols: u16) -> Terminal {
    home.terminal()
        .size(cols, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn idling(server: &FakeImap) -> bool {
    server.commands().iter().any(|c| c == "IDLE")
}

fn message(sender: &'static str, subject: &str, day: u32, body: FakeBody) -> FakeMessage {
    FakeMessage::new(sender, subject, &format!("2024-11-{day:02}T09:00:00Z")).body(body)
}

const NOTES: &str = "Hi all,\r\n\r\nHere are this week's notes. The analytical engine \
    prototype now runs the full Bernoulli program without a single jam, which is a first.\r\n\
    \r\n\
    > > Can it also print the table it computes, or only show it on the dials? A printed \
    copy would save a great deal of copying by hand.\r\n\
    > Yes: the printer arrived on Tuesday.\r\n\
    \r\n\
    Thanks,\r\n\
    Ada\r\n\r\n\r\n";

/// The newest has a plain part and an attachment.
fn kinds() -> Vec<FakeMessage> {
    let notes = FakeBody::multipart(
        "mixed",
        vec![FakeBody::plain(NOTES), FakeBody::file("application", "pdf")],
    );
    vec![
        message(
            "Charles",
            "Only attachments",
            15,
            FakeBody::multipart("mixed", vec![FakeBody::file("image", "png")]),
        ),
        message(
            "Newsletter",
            "Html only",
            16,
            FakeBody::text("html", "7bit", "<p>Only markup here</p>"),
        ),
        message("Ada Lovelace", "Weekly notes", 17, notes)
            .to("Charles Babbage", "charles@example.com")
            .cc("Mary Somerville", "mary@example.com"),
    ]
}

fn notes_shown(screen: &Screen) -> bool {
    screen.contains("Bernoulli program") && screen.contains("Hi all, Here are")
}

// The layout from the main screen prototype: side by side from 84 columns,
// stacked below; the quote prefix survives wrapping. The header names who
// wrote to whom, `To` then `Cc`, with the date at the right.
#[test]
fn shows_the_preview_beside_or_below_the_list() {
    let server = FakeImap::start(kinds());
    let home = Home::for_server(&server);
    for (name, cols) in [("preview_120", 120), ("preview_80", 80)] {
        server.clear_commands();
        let mut t = postal(&home, cols);
        wait_for(|| idling(&server));
        let screen = t.snapshot_after(notes_shown).unwrap();
        insta::assert_snapshot!(name, screen);
        quit(t);
    }
}

#[test]
fn an_html_only_message_shows_its_html_and_one_without_text_says_so() {
    let server = FakeImap::start(kinds());
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(notes_shown).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.row_text(5).contains("Only markup here"))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("no text")).unwrap();
    quit(t);
}

// A flag changed on another connection is told in a `FETCH` of its own,
// UID and all, amid the answer: stored as the body, it showed a blank Preview.
#[test]
fn flags_told_after_a_body_leave_the_body_whole() {
    let server = FakeImap::start(numbered(1));
    server.tell_flags_after_bodies();
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    quit(t);
}

// Gmail does not answer for a Message the fetch connection was not told
// of yet, and may not tell of it: asked first, its body would read as gone.
#[test]
fn the_body_of_a_message_the_fetch_connection_was_not_told_of_comes_at_once() {
    let server = FakeImap::start(numbered(1));
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    wait_for(|| idling(&server));
    server.clear_commands();

    let body = FakeBody::plain("Body number 2");
    server.deliver(message("Sender", "Subject 2", 2, body));
    wait_for(|| home.cached_bodies() == 2);
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| previewed(s, 2)).unwrap();
    quit(t);

    let asked = format!("UID FETCH {} (UID BODYSTRUCTURE)", FIRST_UID + 1);
    let commands = server.commands();
    // Only an `EXAMINE` tells that connection of it for certain.
    let examine = "EXAMINE \"INBOX\"";
    let first = commands.iter().find(|c| **c == asked || *c == examine);
    assert_eq!(first.map(String::as_str), Some(examine), "{commands:#?}");
    assert!(commands.contains(&asked), "{commands:#?}");
}

// Examined again for each body, a Folder costs a round trip more every time.
#[test]
fn a_body_the_open_folder_covers_is_asked_for_with_no_other_examine() {
    let server = FakeImap::start(numbered(20));
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 20)).unwrap();
    wait_for(|| home.cached_bodies() == 3 && idling(&server));
    server.clear_commands();

    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    quit(t);

    let commands = server.commands();
    let asked = format!("UID FETCH {FIRST_UID} (UID BODYSTRUCTURE)");
    assert!(commands.contains(&asked), "{commands:#?}");
    let examined = commands.iter().any(|c| c.starts_with("EXAMINE"));
    assert!(!examined, "{commands:#?}");
}

// Opened, a Message gone from the server unheard of leaves the list: its
// error would otherwise stay there for good.
#[test]
fn a_message_whose_body_the_server_no_longer_has_leaves_the_list() {
    let server = FakeImap::start(six());
    // Polled, not idled on: the expunge is not heard of before the body is asked.
    server.without_idle();
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    wait_for(|| home.cached_bodies() == 3);

    server.expunge(FIRST_UID);
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains("/5 ") && !s.contains("Subject 1"))
        .unwrap();
    // Its neighbours, asked for after it, still come.
    wait_for(|| home.cached_bodies() == 5);
    quit(t);

    let asked = format!("UID FETCH {FIRST_UID} (UID BODYSTRUCTURE)");
    let commands = server.commands();
    let times = commands.iter().filter(|c| **c == asked).count();
    assert_eq!(times, 1, "{commands:#?}");
}

/// UIDs 101 to 106, the newest last, so the list shows 106 first.
fn six() -> Vec<FakeMessage> {
    numbered(6)
}

/// Messages from day 1 to day `days`, each body naming its day.
fn numbered(days: u32) -> Vec<FakeMessage> {
    (1..=days)
        .map(|day| {
            let body = FakeBody::plain(&format!("Body number {day}"));
            message("Sender", &format!("Subject {day}"), day, body)
        })
        .collect()
}

/// Whether the Preview at 120 columns shows Message `n` of `six`, not
/// only its Snippet in the list.
fn previewed(screen: &Screen, n: u32) -> bool {
    screen.row_text(5).contains(&format!("Body number {n}"))
}

// An emoji with a presentation selector drawn over text took one column more
// than it has: its row moved right, and the ends of its words stayed behind.
#[test]
fn an_emoji_drawn_over_text_leaves_its_row_in_place() {
    const EMOJI: &str = "❄️Не пропускай! 30% на Silver и Gold.";
    let long = "x".repeat(50);
    let server = FakeImap::start(vec![
        message("Cy", "Last", 15, FakeBody::plain("Bye")),
        message("Bo", "Sale", 16, FakeBody::plain(EMOJI)),
        message("Al", "First", 17, FakeBody::plain(&long)),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| body_row(s) == long).unwrap();
    for (subject, body) in [("Sale", EMOJI), ("Last", "Bye")] {
        t.send(Key::Char('j')).unwrap();
        let screen = t
            .snapshot_after(|s| s.contains(&format!("Subject {subject}")))
            .unwrap();
        assert_eq!(body_row(&screen), body, "{screen}");
    }

    quit(t);
}

/// The first row of the Preview's body, beside the list.
fn body_row(screen: &Screen) -> String {
    let row = screen.row_text(5);
    let inside = row.trim_end().trim_end_matches('│');
    let (_, body) = inside.rsplit_once('│').unwrap_or_default();
    body.trim().to_owned()
}

fn uid_fetch(uids: &str) -> String {
    format!("UID FETCH {uids} {BODY}")
}

#[test]
fn selecting_a_row_fetches_it_and_its_neighbours() {
    let server = FakeImap::start(six());
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    wait_for(|| home.cached_bodies() == 6);
    quit(t);

    // The selection is fetched alone, so it never waits on its neighbours.
    let commands = server.commands();
    let fetches: Vec<_> = commands.iter().filter(|c| c.contains(BODY)).collect();
    assert_eq!(
        fetches,
        [
            &uid_fetch("106"),
            &uid_fetch("104,105"),
            &uid_fetch("101"),
            &uid_fetch("102,103"),
        ],
        "{commands:#?}"
    );

    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let mut statement = cache.prepare("SELECT key FROM body ORDER BY key").unwrap();
    let keys: Vec<i64> = statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let msgids: Vec<_> = (FIRST_UID..FIRST_UID + 6)
        .map(|uid| server.msgid(uid).cast_signed())
        .collect();
    assert_eq!(keys, msgids);

    // A second run shows every body from the Cache.
    server.clear_commands();
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    wait_for(|| idling(&server));
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    quit(t);
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.contains("BODY.PEEK[HEADER]")),
        "{commands:#?}"
    );
}

// In Reading the cursor's body is the selection: fetched alone and first,
// the other unfolded ones after it.
#[test]
fn reading_fetches_the_body_at_the_cursor_first() {
    let messages = (1..=3)
        .map(|day| {
            let body = FakeBody::plain(&format!("Body number {day}"));
            message("Sender", "Plans", day, body).in_thread(0).unread()
        })
        .collect();
    let server = FakeImap::start(messages);
    // The body index would fetch them first.
    server.stall(Stall::Index);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 3)).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| {
        s.contains(" 1/3 ") && s.contains("Body number 1") && s.contains("Body number 2")
    })
    .unwrap();
    quit(t);

    let commands = server.commands();
    let fetches: Vec<_> = commands.iter().filter(|c| c.contains(BODY)).collect();
    assert_eq!(
        fetches,
        [&uid_fetch("103"), &uid_fetch("101"), &uid_fetch("102")],
        "{commands:#?}"
    );
}

// Outside Gmail UIDs start over in each Folder, and servers give several one
// UIDVALIDITY: a body cached for one is not the other's.
#[test]
fn folders_sharing_a_uidvalidity_preview_their_own_bodies() {
    let server = FakeImap::start(numbered(1));
    server.without_gmail();
    // Past the Snippet, so the Preview alone shows it.
    let past = format!("{}blueprint", "Filler words. ".repeat(20));
    let plans = message("Bob", "Plans", 1, FakeBody::plain(&past));
    server.add_folder("Projects", &[], vec![plans]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    show_until(&mut t, "projects", "Projects", "blueprint");
    quit(t);
}

/// Projects holding one Message, "Old plans", under UID `FIRST_UID`, cached
/// with its body yet to be fetched. The Folder pass walks All Mail alone and
/// the index has the body, so only its Preview opens Projects again.
fn with_old_plans(server: &FakeImap, home: &Home) {
    server.add_folder("[Gmail]/All Mail", &["\\All"], Vec::new());
    let plans = message("Bob", "Old plans", 1, FakeBody::plain("The old body"));
    server.add_folder("Projects", &[], vec![plans]);
    let t = postal(home, 120);
    let cached = || {
        rows(
            home,
            "SELECT count(*) FROM message WHERE subject = 'Old plans' AND bodied",
        )
    };
    wait_for(|| cached() == 1);
    quit(t);
}

fn rows(home: &Home, count: &str) -> i64 {
    // Read only: opened first, it would make an empty Cache, which Postal
    // takes for an old one and puts another in place of.
    rusqlite::Connection::open_with_flags(
        home.cache_path(),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .and_then(|cache| cache.query_row(count, [], |row| row.get(0)))
    .unwrap_or(0)
}

/// Enough Messages that `FIRST_UID` names the newest once they are numbered
/// from 1.
fn new_plans() -> Vec<FakeMessage> {
    // Past the Snippet, so the Preview alone shows it.
    let body = format!("{}strangersbody", "Filler words. ".repeat(20));
    let plans = |day| message("Yan", "New plans", day, FakeBody::plain(&body));
    let mut all: Vec<_> = (1..FIRST_UID).map(|_| plans(2)).collect();
    all.push(plans(3));
    all
}

fn search(t: &mut Terminal, words: &str, subject: &str) {
    t.send(Key::Char('/')).unwrap();
    t.send_str(words).unwrap();
    wait_selected(t, subject);
}

// The Cache's UID names another Message once the server renumbered the
// Folder: its body must not show under the cached one. The Folder is then
// cached anew, and the refusal of that UID does not outlive the old rows.
#[test]
fn a_renumbered_folder_previews_each_message_with_its_own_body() {
    let server = FakeImap::start(numbered(1));
    let home = Home::for_server(&server);
    with_old_plans(&server, &home);

    server.renumber_folder("Projects", new_plans());
    server.stall(Stall::Examined);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    search(&mut t, "plans", "Old plans");
    t.wait_until(|s| s.contains("Couldn't load: the server renumbered its Folder"))
        .unwrap();

    server.release();
    wait_selected(&mut t, "New plans");
    t.wait_until(|s| s.contains("strangersbody")).unwrap();
    quit(t);
}

// Another Folder cached anew is no reason to ask again for a body of the one
// shown.
#[test]
fn a_refused_body_is_not_asked_for_again_as_another_folder_is_cached_anew() {
    let server = FakeImap::start(six());
    let newest = FIRST_UID + 5;
    server.refuse_body(newest);
    let home = Home::for_server(&server);
    with_old_plans(&server, &home);

    server.renumber_folder("Projects", new_plans());
    server.stall(Stall::Examined);
    let mut t = postal(&home, 120);
    let refused = |s: &Screen| s.contains("Couldn't load: Some messages");
    t.wait_until(refused).unwrap();
    search(&mut t, "plans", "Old plans");
    t.wait_until(|s| s.contains("Couldn't load: the server renumbered its Folder"))
        .unwrap();
    support::escape(&mut t, refused);
    let asked = || {
        let commands = server.commands().into_iter();
        let uid = newest.to_string();
        commands
            .filter(|c| c.contains(BODY) && c.contains(&uid))
            .count()
    };
    let before = asked();
    server.release();
    let anew = "SELECT count(*) FROM message WHERE subject = 'New plans'";
    wait_for(|| rows(&home, anew) > 0);
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(asked(), before);
    quit(t);
}

#[test]
fn a_body_whose_folder_is_gone_says_so() {
    let server = FakeImap::start(numbered(1));
    let home = Home::for_server(&server);
    with_old_plans(&server, &home);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    // Once both connections listed the Folders, nothing else tells of it.
    wait_for(|| {
        let log = std::fs::read_to_string(home.log_path()).unwrap();
        log.matches("listed 3 Folders").count() == 2
    });
    server.remove_folder("Projects");
    search(&mut t, "plans", "Old plans");
    t.wait_until(|s| s.contains("Couldn't load: its Folder is gone"))
        .unwrap();
    quit(t);
}

// A Search shows Messages of Folders not on screen: a resync of the shown one
// would leave the row there.
#[test]
fn a_match_in_another_folder_gone_from_the_server_leaves_the_search() {
    let server = FakeImap::start(numbered(1));
    let home = Home::for_server(&server);
    with_old_plans(&server, &home);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    server.take("Projects", FIRST_UID);
    // Answered at once, the match may be gone before it is seen.
    server.stall(Stall::Search);
    search(&mut t, "plans", "Old plans");
    server.release();
    t.wait_until(|s| !s.contains("Old plans")).unwrap();
    quit(t);
}

// The Folder may be refetched while a body is on the wire: the UID it was
// asked by names another row by the time it comes.
#[test]
fn a_body_fetched_before_a_renumbering_is_not_written_after_it() {
    let server = FakeImap::start(numbered(1));
    let home = Home::for_server(&server);
    with_old_plans(&server, &home);

    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 1)).unwrap();
    server.clear_commands();
    server.stall(Stall::Body);
    search(&mut t, "plans", "Old plans");
    wait_for(|| {
        server
            .commands()
            .contains(&uid_fetch(&FIRST_UID.to_string()))
    });

    server.renumber_folder("Projects", new_plans());
    escape(&mut t, |s| !hint_line(s).contains("/plans"));
    show(&mut t, "projects");
    wait_for(|| {
        rows(
            &home,
            "SELECT count(*) FROM message WHERE subject = 'New plans'",
        ) == 101
    });
    server.release();
    wait_for(|| {
        let log = std::fs::read_to_string(home.log_path()).unwrap();
        log.contains("Projects was renumbered under a fetch")
    });
    quit(t);
}

#[test]
fn a_server_without_gmail_extensions_keys_bodies_by_folder_and_uid() {
    let server = FakeImap::start(six());
    server.without_gmail();
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    quit(t);

    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.contains("X-GM-MSGID")),
        "{commands:#?}"
    );
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let key: i64 = cache
        .query_row("SELECT body_key FROM message WHERE uid = 106", [], |row| {
            row.get(0)
        })
        .unwrap();
    // Another key would leave every body cached before it out of reach.
    assert_eq!(key, -6_465_582_895_662_076_256);
}

#[test]
fn a_preview_not_yet_fetched_shows_a_placeholder_and_never_blocks() {
    let server = FakeImap::start(six());
    server.stall(Stall::Body);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Loading…") && s.contains(" 1/6 "))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    // The header comes from the row, so it shows before the body.
    t.wait_until(|s| {
        s.contains("Loading…") && s.contains(" 2/6 ") && s.contains("Subject Subject 5")
    })
    .unwrap();

    server.release();
    t.wait_until(|s| previewed(s, 5)).unwrap();
    quit(t);
}

// Scrolling past rows whose bodies are not in yet must not queue them: the
// selection comes next, and rows scrolled past are never fetched.
#[test]
fn scrolling_past_unfetched_rows_fetches_only_where_it_stops() {
    let server = FakeImap::start(numbered(30));
    server.stall(Stall::Body);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Loading…") && s.contains(" 1/30 "))
        .unwrap();
    // The placeholder shows before the fetch connection is up; scrolling
    // first would leave row 1 never asked for.
    wait_for(|| server.commands().contains(&uid_fetch("130")));
    for row in 2..=6 {
        t.send(Key::Char('j')).unwrap();
        t.wait_until(|s| s.contains(&format!(" {row}/30 ")))
            .unwrap();
    }

    server.release();
    t.wait_until(|s| previewed(s, 25)).unwrap();
    wait_for(|| home.cached_bodies() == 6);
    quit(t);

    let commands = server.commands();
    let fetches: Vec<_> = commands.iter().filter(|c| c.contains(BODY)).collect();
    assert_eq!(
        fetches[..2],
        [&uid_fetch("130"), &uid_fetch("125")],
        "{commands:#?}"
    );
    assert!(
        !fetches
            .iter()
            .any(|c| c.contains("128") || c.contains("129")),
        "{commands:#?}"
    );
}

/// The first row of the Preview's text at 80 columns, 30 rows.
fn top(screen: &Screen) -> String {
    screen.row_text(14).trim_matches(['│', ' ']).to_owned()
}

/// Waits for `expected` on the body's first row, under a header that
/// stays put.
fn wait_top(t: &mut Terminal, expected: &str) {
    t.wait_until(|s| {
        let body = s.row_text(18).trim_matches(['│', ' ']).to_owned();
        top(s).starts_with("From") && body == expected
    })
    .unwrap();
}

#[test]
fn scrolls_half_a_page_and_back_to_the_top_on_another_message() {
    let lines: Vec<_> = (1..=40).map(|n| format!("Line {n}")).collect();
    let long = FakeBody::plain(&lines.join("\r\n"));
    let server = FakeImap::start(vec![
        message("Sender", "Short", 1, FakeBody::plain("Short body")),
        message("Sender", "Long", 2, long),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 80);
    t.wait_until(|s| top(s).starts_with("From") && s.row_text(18).contains("Line 1"))
        .unwrap();

    // 14 rows of text: half a page is 7, scrolling the 10 body rows under
    // the header and its rule.
    t.send(Key::Ctrl('d')).unwrap();
    wait_top(&mut t, "Line 8");
    t.send(Key::PageDown).unwrap();
    wait_top(&mut t, "Line 15");
    t.send(Key::Ctrl('u')).unwrap();
    wait_top(&mut t, "Line 8");
    // Scrolling stops with the last line at the bottom.
    for _ in 0..10 {
        t.send(Key::Ctrl('d')).unwrap();
    }

    wait_top(&mut t, "Line 31");
    t.send(Key::PageUp).unwrap();
    wait_top(&mut t, "Line 24");

    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Short body")).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| top(s).starts_with("From") && s.contains("Line 1"))
        .unwrap();
    quit(t);
}

// The next mail is as long, so its length alone does not bring it to its top.
#[test]
fn a_scrolled_preview_starts_over_on_the_next_mail_and_stays_where_no_key_moves() {
    let long = |name: &str| {
        let lines: Vec<_> = (1..=40).map(|n| format!("{name} {n}")).collect();
        FakeBody::plain(&lines.join("\r\n"))
    };
    let server = FakeImap::start(vec![
        message("Sender", "Older", 1, long("Older")),
        message("Sender", "Newer", 2, long("Newer")),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 80);
    t.wait_until(|s| s.row_text(18).contains("Newer 1"))
        .unwrap();
    t.send(Key::Ctrl('d')).unwrap();
    wait_top(&mut t, "Newer 8");
    // Already on the first row, `k` moves nothing, and `Ctrl-D` goes on.
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Ctrl('d')).unwrap();
    wait_top(&mut t, "Newer 15");
    t.send(Key::Char('j')).unwrap();
    wait_top(&mut t, "Older 1");
    quit(t);
}

// New mail in another Thread leaves the Preview as scrolled; a reply in the
// Thread shown brings it back to the top, on the new Message.
#[test]
fn new_mail_keeps_the_preview_scrolled_unless_it_joins_the_thread_shown() {
    let lines: Vec<_> = (1..=40).map(|n| format!("Line {n}")).collect();
    let long = FakeBody::plain(&lines.join("\r\n"));
    let server = FakeImap::start(vec![
        message("Sender", "Short", 1, FakeBody::plain("Short body")),
        message("Sender", "Long", 2, long).in_thread(7),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 80);
    t.wait_until(|s| top(s).starts_with("From") && s.row_text(18).contains("Line 1"))
        .unwrap();
    wait_for(|| idling(&server));
    t.send(Key::Ctrl('d')).unwrap();
    wait_top(&mut t, "Line 8");

    server.deliver(message("Other", "Lunch", 3, FakeBody::plain("Lunch?")));
    let screen = t.snapshot_after(|s| s.contains("Lunch")).unwrap();
    assert_eq!(
        screen.row_text(18).trim_matches(['│', ' ']),
        "Line 8",
        "{screen}"
    );

    let replies: Vec<_> = (1..=40).map(|n| format!("Reply {n}")).collect();
    let reply = message(
        "Other",
        "Re: Long",
        4,
        FakeBody::plain(&replies.join("\r\n")),
    );
    server.deliver(reply.in_thread(7));
    wait_top(&mut t, "Reply 1");
    quit(t);
}

// An edit of the Query that keeps the same match selected leaves the
// Preview as scrolled; one that selects another shows that one's top.
#[test]
fn a_query_edit_keeps_the_preview_scrolled_on_the_same_match() {
    let lines = |word: &str| {
        let lines: Vec<_> = (1..=40).map(|n| format!("{word} {n}")).collect();
        FakeBody::plain(&lines.join("\r\n"))
    };
    let server = FakeImap::start(vec![
        message("Sender", "Other", 1, lines("Row")),
        message("Sender", "Longer", 2, lines("Line")),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 80);
    t.wait_until(|s| top(s).starts_with("From") && s.row_text(18).contains("Line 1"))
        .unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("long").unwrap();
    t.wait_until(|s| hint_line(s).contains("/long")).unwrap();
    t.send(Key::Ctrl('d')).unwrap();
    wait_top(&mut t, "Line 8");

    t.send_str("e").unwrap();
    let screen = t
        .snapshot_after(|s| hint_line(s).contains("/longe"))
        .unwrap();
    assert_eq!(
        screen.row_text(18).trim_matches(['│', ' ']),
        "Line 8",
        "{screen}"
    );

    for _ in 0.."longe".len() {
        t.send(Key::Backspace).unwrap();
    }

    t.send_str("other").unwrap();
    t.wait_until(|s| hint_line(s).contains("/other")).unwrap();
    wait_top(&mut t, "Row 1");
    quit(t);
}

fn logins(server: &FakeImap) -> usize {
    let commands = server.commands();
    commands
        .iter()
        .filter(|c| c.starts_with("AUTHENTICATE"))
        .count()
}

// Before the server answers at all, a body not in the Cache says the
// Account is connecting rather than loading forever.
#[test]
fn a_body_missing_before_the_first_connection_says_it_is_connecting() {
    let server = FakeImap::start(six());
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    wait_for(|| home.cached_bodies() == 3);
    quit(t);

    server.stall(Stall::Greeting);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains("Connecting…")).unwrap();
    server.release();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    quit(t);
}

// With the server gone, a body not in the Cache says it waits on the
// reconnect, and comes by itself, with its neighbours, once the server is back.
#[test]
fn a_body_missing_while_offline_says_so_and_comes_after_the_reconnect() {
    let server = FakeImap::start(six());
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    wait_for(|| home.cached_bodies() == 3);

    // The fake drops connections on a tick: until then a fetch still succeeds.
    server.fail(Outage::Offline);
    t.wait_until(|s| hint_line(s).contains("offline · retry in"))
        .unwrap();
    t.send(Key::Char('G')).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("Not downloaded yet · reconnecting…"))
        .unwrap();
    assert!(
        screen.contains("From    Sender <someone@example.com>"),
        "{screen}"
    );
    assert!(screen.contains("Subject Subject 1"), "{screen}");
    assert!(screen.contains("Fri, 1 Nov 2024 09:00"), "{screen}");

    t.send(Key::Char('|')).unwrap();
    t.wait_until(|s| hint_line(s).contains("not downloaded"))
        .unwrap();
    server.recover();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    wait_for(|| home.cached_bodies() == 6);
    quit(t);
}

// A body the server refuses says why, and only that fetch fails: the
// neighbours still come on the same connection.
#[test]
fn a_refused_body_says_why_and_keeps_the_connection() {
    let server = FakeImap::start(six());
    server.refuse_body(FIRST_UID + 2);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    wait_for(|| home.cached_bodies() == 3);
    let before = logins(&server);

    for _ in 0..3 {
        t.send(Key::Char('j')).unwrap();
    }

    let screen = t
        .snapshot_after(|s| s.contains(" 4/6 ") && s.contains("Couldn't load: Some messages"))
        .unwrap();
    assert!(screen.contains("Subject Subject 3"), "{screen}");
    wait_for(|| home.cached_bodies() == 5);
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| previewed(s, 2)).unwrap();
    quit(t);

    assert_eq!(logins(&server), before);
    let log = std::fs::read_to_string(home.log_path()).unwrap();
    let refused = "Some messages could not be FETCHed (Failure)";
    assert!(
        log.lines()
            .any(|l| l.contains("WARN") && l.contains("refused") && l.contains(refused)),
        "{log}"
    );
    // Its Snippet is refused too, and that cost no connection either.
    assert!(!log.contains("retrying in"), "{log}");
    // A UID shows in the log as its bare number.
    let named = format!("fetching the bodies of [{}] was refused", FIRST_UID + 2);
    assert!(log.contains(&named), "{log}");
}

// One refused body among the neighbours costs only that one: the others
// asked for in the same command still come.
#[test]
fn a_refused_neighbour_leaves_the_rest_of_its_batch_loadable() {
    let server = FakeImap::start(six());
    server.refuse_body(FIRST_UID + 2);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 6)).unwrap();
    wait_for(|| home.cached_bodies() == 3);

    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| s.contains(" 5/6 ") && previewed(s, 2))
        .unwrap();
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| s.contains(" 4/6 ") && s.contains("Couldn't load: Some messages"))
        .unwrap();
    quit(t);
}

/// Messages from day 1 to day `days`, each body naming its day and `bytes`
/// long at least.
fn padded(days: u32, bytes: usize) -> Vec<FakeMessage> {
    (1..=days)
        .map(|day| {
            let padding = "padding\r\n".repeat(bytes / 9);
            let body = FakeBody::plain(&format!("Body number {day}\r\n{padding}"));
            message("Sender", &format!("Subject {day}"), day, body)
        })
        .collect()
}

// The Cache keeps 200 MB of bodies: a few large ones all stay.
#[test]
fn bodies_past_a_megabyte_all_stay_cached() {
    let server = FakeImap::start(padded(3, 400 * 1024));
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| previewed(s, 3)).unwrap();
    wait_for(|| home.cached_bodies() == 3);
    quit(t);
}

// Past the cap the least recently used body goes, so the Cache stops
// growing: here the cap holds one body.
#[test]
fn bodies_past_the_cap_leave_the_cache() {
    let server = FakeImap::start(padded(6, 3000));
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("POSTAL_BODY_CAP", "5000")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| previewed(s, 6)).unwrap();
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| previewed(s, 1)).unwrap();
    wait_for(|| server.commands().join("\n").matches(BODY).count() >= 4);
    quit(t);
    assert_eq!(home.cached_bodies(), 1);
}
