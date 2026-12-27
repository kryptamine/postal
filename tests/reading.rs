//! `Enter` reads the selected Thread full screen as a stack of Messages,
//! with keys of its own, until `q` or `Esc` goes back to the list.

use crate::support;

use std::{fmt::Write, time::Duration};

use support::{
    browser::Browser,
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Stall},
    home::Home,
    quit, wait_for,
};
use termlens::{Key, Screen, Terminal};

fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(100, 16)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Forty numbered lines, more than one screen holds.
fn long_body() -> FakeBody {
    let lines: Vec<String> = (1..=40).map(|n| format!("Line {n:02}")).collect();
    FakeBody::plain(&lines.join("\r\n"))
}

fn two_messages() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Ada", "Older", "2024-11-17T09:00:00Z")
            .body(FakeBody::plain("Older body")),
        FakeMessage::new("Bob", "Newer", "2024-11-18T09:00:00Z").body(long_body()),
    ]
}

fn listed(screen: &Screen) -> bool {
    screen.contains(" Inbox ") && screen.contains("Line 01")
}

fn reading(screen: &Screen) -> bool {
    !screen.contains(" Inbox ") && screen.row_text(screen.rows() - 1).contains("q back")
}

// The list gives way to the Message, and j/k move through it, not through
// the list: the next Message never shows.
#[test]
fn enter_reads_the_message_full_screen_and_q_goes_back() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(listed).unwrap();

    t.send(Key::Enter).unwrap();
    let screen = t.snapshot_after(reading).unwrap();
    assert!(screen.contains("From    Bob"), "{screen}");

    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Line 03") && !s.contains("Line 01"))
        .unwrap();
    t.send(Key::Char('G')).unwrap();
    let screen = t.snapshot_after(|s| s.contains("Line 40")).unwrap();
    assert!(!screen.contains("Older body"), "{screen}");
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| s.contains("From    Bob")).unwrap();

    // `q` leaves the Message, not Postal.
    t.send(Key::Char('q')).unwrap();
    t.wait_until(listed).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(reading).unwrap();
    escape(&mut t, listed);
    t.send(Key::Char('q')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

// The full-screen Message belongs to the Message it was opened on: once
// that one is gone, the list comes back on the one selected after it.
#[test]
fn reading_ends_when_the_message_is_expunged() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(listed).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(reading).unwrap();

    server.expunge(FIRST_UID + 1);
    t.wait_until(|s| s.contains(" Inbox ") && s.contains("Older body"))
        .unwrap();
    t.send(Key::Char('q')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

#[test]
fn the_help_popup_lists_the_reading_keys() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(80, 24)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(reading).unwrap();
    t.send(Key::Char('?')).unwrap();
    let screen = t.snapshot_after(|s| s.contains(" Help ")).unwrap();
    insta::assert_snapshot!(screen);
    escape(&mut t, |s| !s.contains(" Help "));
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

/// Postal at 30 rows, past its first frame: a key sent before it goes with
/// the answer to the colour query.
fn tall(home: &Home, browser: &Browser) -> Terminal {
    let mut t = home
        .terminal()
        .size(100, 30)
        .env("PATH", browser.path())
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains(" Inbox ")).unwrap();
    t
}

fn reply(sender: &'static str, body: &str, day: u32) -> FakeMessage {
    let date = format!("2024-03-{day:02}T09:00:00Z");
    FakeMessage::new(sender, "Plans", &date)
        .body(FakeBody::plain(body))
        .in_thread(0)
}

fn conversation(bob_unread: bool) -> Vec<FakeMessage> {
    let bob = reply("Bob", "Bob answers", 2);
    vec![
        reply("Ada", "Ada asks", 1),
        if bob_unread { bob.unread() } else { bob },
        reply("Cid", "Cid agrees", 3),
        reply("Dee", "Dee settles it", 4),
    ]
}

fn folded(screen: &Screen, sender: &str, snippet: &str, date: &str) -> bool {
    (0..screen.rows()).any(|row| {
        let text = screen.row_text(row);
        !text.contains("From")
            && text.contains(sender)
            && text.contains(snippet)
            && text.contains(date)
    })
}

fn read_thread(t: &mut Terminal) {
    t.wait_until(|s| s.contains("Dee settles it")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(reading).unwrap();
}

fn row_of(screen: &Screen, text: &str) -> u16 {
    (0..screen.rows())
        .find(|&row| screen.row_text(row).contains(text))
        .unwrap_or_else(|| panic!("no {text}: {screen}"))
}

// On entry the newest and every Unread Message are open, the rest one line
// each, and the cursor marks the oldest Unread.
#[test]
fn reading_unfolds_the_newest_and_the_unread_and_starts_on_the_oldest_unread() {
    let server = FakeImap::start(conversation(true));
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);

    let screen = t
        .snapshot_after(|s| {
            s.contains("Bob answers")
                && s.contains("Dee settles it")
                && folded(s, "Ada", "Ada asks", "2024-03-01")
                && folded(s, "Cid", "Cid agrees", "2024-03-03")
        })
        .unwrap();
    assert!(screen.contains(" 2/4 ┐"), "{screen}");
    // The border names the Thread once, so no Message repeats its subject.
    assert!(screen.contains("┌ Plans · Ada, Bob, Cid, Dee "), "{screen}");
    assert!(!screen.contains("Subject"), "{screen}");
    assert!(screen.contains("│▎From    Bob"), "{screen}");
    assert!(screen.contains("│ From    Dee"), "{screen}");
    assert!(!screen.contains("From    Ada"), "{screen}");
    assert!(!screen.contains("From    Cid"), "{screen}");
    // One order from the top down, the way the Messages came, so the top
    // is never taken for the latest.
    let rows = ["Ada asks", "From    Bob", "Cid agrees", "From    Dee"].map(|t| row_of(&screen, t));
    assert!(rows.is_sorted(), "{rows:?}: {screen}");
    quit(t);
}

#[test]
fn with_nothing_unread_only_the_newest_is_unfolded_and_has_the_cursor() {
    let server = FakeImap::start(conversation(false));
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);

    let screen = t
        .snapshot_after(|s| {
            s.contains("│▎From    Dee") && folded(s, "Ada", "Ada asks", "2024-03-01")
        })
        .unwrap();
    assert!(screen.contains(" 4/4 "), "{screen}");
    assert!(!screen.contains("From    Bob"), "{screen}");
    quit(t);
}

// The read middle of a Thread takes one line, so the newest is not a
// screen of old ones away; Enter puts each of them on its own line.
#[test]
fn the_folded_middle_of_a_thread_is_one_line_until_opened() {
    let server = FakeImap::start(conversation(false));
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);

    let screen = t
        .snapshot_after(|s| s.contains("│▎From    Dee") && s.contains("2 earlier messages"))
        .unwrap();
    assert!(!screen.contains("Bob answers"), "{screen}");
    assert!(!screen.contains("Cid agrees"), "{screen}");
    let rows = ["Ada asks", "2 earlier messages", "From    Dee"].map(|t| row_of(&screen, t));
    assert!(rows.is_sorted(), "{rows:?}: {screen}");

    t.send(Key::Char('p')).unwrap();
    t.wait_until(|s| s.contains("│▎··· 2 earlier messages") && s.contains(" 2/4 "))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| {
            folded(s, "Bob", "Bob answers", "2024-03-02")
                && folded(s, "Cid", "Cid agrees", "2024-03-03")
        })
        .unwrap();
    assert!(screen.contains("│▎Bob"), "{screen}");
    assert!(!screen.contains("earlier messages"), "{screen}");
    t.send(Key::Char('n')).unwrap();
    t.wait_until(|s| s.contains("│▎Cid") && s.contains(" 3/4 "))
        .unwrap();
    quit(t);
}

// `n` and `p` move the cursor a Message at a time and stop at either end.
#[test]
fn n_and_p_move_the_cursor_through_the_thread() {
    let server = FakeImap::start(conversation(true));
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);
    t.wait_until(|s| s.contains(" 2/4 ")).unwrap();

    for (key, title) in [
        ('p', " 1/4 "),
        ('p', " 1/4 "),
        ('n', " 2/4 "),
        ('n', " 3/4 "),
        ('n', " 4/4 "),
        ('n', " 4/4 "),
        ('p', " 3/4 "),
    ] {
        t.send(Key::Char(key)).unwrap();
        t.wait_until(|s| s.contains(title)).unwrap();
    }

    quit(t);
}

// Enter and Space fold the Message at the cursor and unfold it again; a
// folded one opens on its own body.
#[test]
fn enter_and_space_fold_and_unfold_the_message_at_the_cursor() {
    let server = FakeImap::start(conversation(true));
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);
    t.wait_until(|s| s.contains("From    Bob")).unwrap();

    t.send(Key::Enter).unwrap();
    t.wait_until(|s| !s.contains("From    Bob") && folded(s, "Bob", "Bob answers", "2024-03-02"))
        .unwrap();
    t.send(Key::Char(' ')).unwrap();
    t.wait_until(|s| s.contains("│▎From    Bob")).unwrap();

    t.send(Key::Char('n')).unwrap();
    t.send(Key::Char(' ')).unwrap();
    let screen = t.snapshot_after(|s| s.contains("│▎Cid agrees")).unwrap();
    assert!(screen.contains("│▎From    Cid"), "{screen}");
    assert!(screen.contains("From    Bob"), "{screen}");
    quit(t);
}

fn numbered(tag: &str) -> FakeBody {
    let lines: Vec<String> = (1..=40).map(|n| format!("{tag} {n:02}")).collect();
    FakeBody::plain(&lines.join("\r\n"))
}

// A Message scrolled past its top keeps its header pinned over the window
// with a rule under it, as the Preview does; the body scrolls beneath.
#[test]
fn a_scrolled_message_keeps_its_header_on_top() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(listed).unwrap();
    t.send(Key::Enter).unwrap();
    // Until the body renders at Reading's width, laying it out clamps the
    // scroll to its placeholder, and the first `j`s are lost.
    t.wait_until(|s| reading(s) && s.contains("Line 01"))
        .unwrap();

    for _ in 0..10 {
        t.send(Key::Char('j')).unwrap();
    }

    let screen = t
        .snapshot_after(|s| s.row_text(4).contains("Line 11"))
        .unwrap();
    insta::assert_snapshot!(screen);
    quit(t);
}

fn long(sender: &'static str, day: u32) -> FakeMessage {
    let date = format!("2024-03-{day:02}T09:00:00Z");
    FakeMessage::new(sender, "Long", &date)
        .body(numbered(sender))
        .in_thread(0)
        .unread()
}

// The next Message pushes a pinned header up as the last rows of its own
// Message leave, so the two headers never overlap.
#[test]
fn the_next_message_pushes_a_pinned_header_up() {
    let server = FakeImap::start(vec![long("Ada", 1), long("Bob", 2)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bob 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" 1/2 ") && s.contains("Ada 01"))
        .unwrap();

    // Ada's 43 rows end two rows below the top: her header's last two.
    for _ in 0..41 {
        t.send(Key::Char('j')).unwrap();
    }

    let screen = t
        .snapshot_after(|s| s.row_text(1).contains("To") && s.row_text(4).contains("From    Bob"))
        .unwrap();
    insta::assert_snapshot!(screen);

    // Two rows on, the window starts on the blank row between the two.
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.row_text(2).contains("From    Bob"))
        .unwrap();
    quit(t);
}

// j/k, ^d/^u and g/G scroll the stack as one page, from the end of one
// Message into the next, and the cursor follows to a Message still shown.
#[test]
fn scrolling_runs_across_messages_and_the_cursor_follows() {
    let server = FakeImap::start(vec![long("Ada", 1), long("Bob", 2)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bob 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" 1/2 ") && s.contains("Ada 01"))
        .unwrap();

    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains("Bob 40") && s.contains(" 2/2 "))
        .unwrap();
    t.send(Key::Char('g')).unwrap();
    t.wait_until(|s| s.contains("From    Ada") && s.contains(" 1/2 "))
        .unwrap();

    // 13 rows shown, 6 to a half page: Ada's last lines over Bob's header.
    for _ in 0..6 {
        t.send(Key::Ctrl('d')).unwrap();
    }

    let screen = t
        .snapshot_after(|s| s.contains("Ada 40") && s.contains("From    Bob"))
        .unwrap();
    assert!(screen.contains(" 1/2 "), "{screen}");
    for key in [
        Key::Char('j'),
        Key::Char('k'),
        Key::Ctrl('d'),
        Key::Ctrl('d'),
    ] {
        t.send(key).unwrap();
    }

    t.wait_until(|s| !s.contains("Ada 40") && s.contains(" 2/2 "))
        .unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.send(Key::Ctrl('u')).unwrap();
    t.wait_until(|s| s.contains("Ada 40") && s.contains(" 2/2 "))
        .unwrap();
    quit(t);
}

// `o` labels the links of every unfolded body on screen as one set, and
// a label opens the URL of the Message it sits in.
#[test]
fn hint_mode_labels_links_across_two_unfolded_messages() {
    let html = |sender: &'static str, day: u32| {
        let date = format!("2024-03-{day:02}T09:00:00Z");
        let url = format!("https://example.com/{sender}");
        let body = format!("<p>See <a href=\"{url}\">the {sender} link</a>.</p>");
        FakeMessage::new(sender, "Links", &date)
            .body(FakeBody::text("html", "7bit", body))
            .in_thread(0)
            .unread()
    };

    let server = FakeImap::start(vec![html("Ada", 1), html("Bob", 2)]);
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    // The text View moves a link right of its label.
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| s.contains("See the Bob link")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| {
        reading(s) && s.contains("See the Ada link") && s.contains("See the Bob link")
    })
    .unwrap();

    t.send(Key::Char('o')).unwrap();
    t.wait_until(|s| s.contains("See athe Ada link") && s.contains("See sthe Bob link"))
        .unwrap();
    t.send(Key::Char('s')).unwrap();
    browser.wait_for(&["https://example.com/Bob"]);
    t.wait_until(|s| s.contains("See the Bob link")).unwrap();
    quit(t);
}

// The Account's own Messages are muted, so a Thread with one person reads
// as a conversation and not as a column of From lines.
#[test]
fn the_accounts_own_messages_are_muted() {
    let server = FakeImap::start(vec![
        reply("Ada", "Ada asks", 1),
        reply("Ada", "I answer", 2).sent_by_me(),
        reply("Ada", "Dee settles it", 3),
    ]);
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);

    let screen = t
        .snapshot_after(|s| {
            folded(s, "me", "I answer", "2024-03-02") && folded(s, "Ada", "Ada asks", "2024-03-01")
        })
        .unwrap();
    assert!(style_after(&screen, "I answer", "│ ").dim, "{screen}");
    assert!(!style_after(&screen, "Ada asks", "│ ").dim, "{screen}");

    t.send(Key::Char('p')).unwrap();
    t.send(Key::Char(' ')).unwrap();
    let screen = t
        .snapshot_after(|s| {
            s.contains("│▎From    ")
                && s.contains("I answer")
                && !folded(s, "me", "I answer", "2024-03-02")
        })
        .unwrap();
    let from = "│▎From    ";
    assert!(style_after(&screen, from, from).dim, "{screen}");
    quit(t);
}

fn style_after(screen: &Screen, text: &str, before: &str) -> termlens::Style {
    let row = row_of(screen, text);
    let line = screen.row_text(row);
    let (head, _) = line.split_once(before).unwrap();
    let col = head.chars().count() + before.chars().count();
    *screen
        .cell(row, u16::try_from(col).unwrap())
        .unwrap()
        .style()
}

// A Message that arrives in the open Thread is not left folded at its
// bottom: it opens, marked new, until the cursor reaches it.
#[test]
fn a_message_that_joins_the_open_thread_unfolds_marked_new() {
    let server = FakeImap::start(conversation(false));
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    read_thread(&mut t);
    t.wait_until(|s| s.contains("│▎From    Dee")).unwrap();

    server.deliver(reply("Eve", "Eve has news", 5).unread());
    let screen = t
        .snapshot_after(|s| s.contains("Eve has news") && s.contains(" 4/5 "))
        .unwrap();
    let from = screen.row_text(row_of(&screen, "From    Eve"));
    assert!(from.contains(" new "), "{screen}");
    assert!(
        !screen
            .row_text(row_of(&screen, "From    Dee"))
            .contains(" new "),
        "{screen}"
    );

    t.send(Key::Char('n')).unwrap();
    let screen = t.snapshot_after(|s| s.contains(" 5/5 ")).unwrap();
    assert!(
        !screen
            .row_text(row_of(&screen, "From    Eve"))
            .contains(" new "),
        "{screen}"
    );
    quit(t);
}

// A subject or a sender too long for its row is cut with `…` short of what
// follows it: the border before the place, the date of a folded Message.
#[test]
fn a_long_subject_and_sender_are_cut_short_of_what_follows() {
    const SUBJECT: &str = "Plans for the long weekend away by the sea with everyone we know";
    let message = |sender: &'static str, body: &str, day: u32| {
        let date = format!("2024-03-{day:02}T09:00:00Z");
        FakeMessage::new(sender, SUBJECT, &date)
            .body(FakeBody::plain(body))
            .in_thread(0)
    };
    let server = FakeImap::start(vec![
        message(
            "Bartholomew Montgomery-Fitzwilliam of Little Snoring on the Marsh",
            "Ada asks",
            1,
        ),
        message("Dee", "Dee settles it", 4),
    ]);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(80, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Dee settles it")).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t.snapshot_after(|s| s.contains(" 2/2 ")).unwrap();
    assert!(screen.row_text(0).ends_with("· Ba… ─ 2/2 ┐"), "{screen}");
    assert!(
        screen.row_text(1).ends_with("on the Mar…  2024-03-01 │"),
        "{screen}"
    );
    quit(t);
}

// Too narrow for them, the place and `new below` are cut at the corners,
// which stay.
#[test]
fn a_pane_too_narrow_for_its_labels_keeps_its_corners() {
    let server = FakeImap::start(vec![long("Ada", 1), long("Bob", 2)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bob 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" 1/2 ") && s.contains("Ada 01"))
        .unwrap();
    server.deliver(long("Cid", 3));
    t.wait_until(|s| s.contains(" 1/3 ")).unwrap();

    t.resize(6, 10).unwrap();
    t.wait_until(|s| s.row_text(0) == "┌ 1/3┐" && s.row_text(8) == "└ new┘")
        .unwrap();
    t.resize(100, 16).unwrap();
    t.wait_until(|s| s.contains(" 1/3 ")).unwrap();
    quit(t);
}

// A jump to a Message below the window scrolls only as far as shows it
// whole, at the bottom, rather than to its top.
#[test]
fn a_jump_down_brings_a_short_message_up_to_the_bottom_row() {
    let short = FakeMessage::new("Dee", "Long", "2024-03-02T09:00:00Z")
        .body(FakeBody::plain("Dee settles it"))
        .in_thread(0)
        .unread();
    let server = FakeImap::start(vec![long("Ada", 1), short, long("Cid", 3)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Cid 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" 1/3 ") && s.contains("Ada 01"))
        .unwrap();
    t.send(Key::Char('n')).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains(" 2/3 ") && !s.contains("Loading…"))
        .unwrap();
    assert!(screen.row_text(13).contains("Dee settles it"), "{screen}");
    assert!(screen.row_text(10).contains("From    Dee"), "{screen}");
    quit(t);
}

// A Message whose body is on its way holds a row for its placeholder
// under its header, so the next one starts below it.
#[test]
fn a_body_still_loading_holds_a_row_under_its_header() {
    let server = FakeImap::start(vec![
        reply("Ada", "Ada asks", 1).unread(),
        reply("Dee", "Dee settles it", 4).unread(),
    ]);
    server.stall(Stall::Body);
    let home = Home::for_server(&server);
    let browser = Browser::new();
    let mut t = tall(&home, &browser);
    t.wait_until(|s| s.contains("Dee settles it")).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains(" 1/2 ") && s.contains("From    Dee"))
        .unwrap();
    let (ada, dee) = (
        row_of(&screen, "From    Ada"),
        row_of(&screen, "From    Dee"),
    );
    assert!(screen.row_text(dee - 2).contains("Loading…"), "{screen}");
    assert_eq!(dee - ada, 5, "{screen}");
    server.release();
    quit(t);
}

// Scrolled under its pinned header, a Message's links are labelled from
// the first row the header leaves, as many as the window shows.
#[test]
fn links_under_a_pinned_header_are_labelled_from_its_rule() {
    let mut links = String::new();
    for n in 1..=40 {
        write!(
            links,
            "<a href=\"https://example.com/{n}\">link {n:02}</a><br>"
        )
        .ok();
    }

    let message = FakeMessage::new("Ada", "Links", "2024-11-18T09:00:00Z")
        .body(FakeBody::text("html", "7bit", links));
    let server = FakeImap::start(vec![message]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("link 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| reading(s) && s.contains("link 01"))
        .unwrap();
    for _ in 0..10 {
        t.send(Key::Char('j')).unwrap();
    }

    t.wait_until(|s| s.contains("link 11") && !s.contains("link 01"))
        .unwrap();
    t.send(Key::Char('o')).unwrap();
    t.wait_until(|s| s.row_text(4).contains("aank 11") && s.row_text(13).contains("sank 20"))
        .unwrap();
    escape(&mut t, |s| s.row_text(4).contains("link 11"));
    quit(t);
}

// A narrow header drops `new` before the date, and the date before the
// sender: each needs its own width again beside the label.
#[test]
fn the_new_mark_and_then_the_date_give_way_as_the_header_narrows() {
    for (cols, dated, new) in [
        (80, true, true),
        (61, true, true),
        (60, true, false),
        (56, true, false),
        (55, false, false),
    ] {
        let server = FakeImap::start(conversation(false));
        let home = Home::for_server(&server);
        let mut t = home
            .terminal()
            .size(cols, 30)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap();
        t.wait_until(|s| s.contains("Dee settles it")).unwrap();
        t.send(Key::Enter).unwrap();
        t.wait_until(|s| s.contains(" 4/4 ")).unwrap();
        server.deliver(reply("Eve", "Eve has news", 5).unread());
        let screen = t.snapshot_after(|s| s.contains("Eve has news")).unwrap();
        let from = screen.row_text(row_of(&screen, "From    Eve"));
        assert_eq!(from.contains("Tue, 5 Mar 2024 09:00"), dated, "{screen}");
        assert_eq!(from.contains("  new  Tue, 5 Mar"), new, "{screen}");
        quit(t);
    }
}

// Joining below the window, the new Message keeps the reader's place, and
// the border says it is there until it shows.
#[test]
fn a_message_that_joins_below_the_window_is_named_on_the_border() {
    let server = FakeImap::start(vec![long("Ada", 1), long("Bob", 2)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Bob 01")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(" 1/2 ") && s.contains("Ada 01"))
        .unwrap();

    // Bob's Message is below the window too, but was there all along.
    assert!(!t.screen().contains("new below"), "{}", t.screen());
    server.deliver(long("Cid", 3));
    let screen = t.snapshot_after(|s| s.contains(" 1/3 ")).unwrap();
    let bottom = screen.row_text(screen.rows() - 2);
    assert!(bottom.contains("new below · G"), "{screen}");
    assert!(screen.contains("Ada 01"), "{screen}");

    // Before Cid's body is in, `G` goes to the end of its header.
    wait_for(|| {
        t.send(Key::Char('G')).unwrap();
        t.wait_until_for(|s| s.contains("Cid 40"), Duration::from_secs(1))
            .is_ok()
    });
    assert!(!t.screen().contains("new below"), "{}", t.screen());
    quit(t);
}
