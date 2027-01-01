use crate::support;

use chrono::{Datelike, Utc};
use support::fake_body::FakeBody;
use support::{
    card::selected_subject,
    escape,
    fake_imap::{FakeImap, FakeMessage, Outage, Stall},
    home::Home,
    picker::wait_picked,
    quit, settled, wait_for,
};
use termlens::{Key, Screen, Terminal};

const FETCH: &str = "FETCH 1:* (UID FLAGS INTERNALDATE ENVELOPE X-GM-MSGID X-GM-THRID X-GM-LABELS BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM)])";

fn postal(home: &Home) -> Terminal {
    postal_with(home, (80, 25), &[])
}

fn postal_with(home: &Home, (cols, rows): (u16, u16), env: &[(&str, &str)]) -> Terminal {
    let mut builder = home.terminal().size(cols, rows);
    for (key, value) in env {
        builder = builder.env(key, value);
    }

    builder.spawn(env!("CARGO_BIN_EXE_postal")).unwrap()
}

fn wait_selected(t: &mut Terminal, subject: &str) {
    t.wait_until(|s| selected_subject(s).as_deref() == Some(subject))
        .unwrap();
}

fn loaded(screen: &Screen) -> bool {
    screen.contains(" · 1/") && settled(screen)
}

fn four_messages() -> Vec<FakeMessage> {
    // Sequence order differs from arrival order: the list must sort by INTERNALDATE.
    vec![
        FakeMessage::new("Alice", "Second newest", "2024-03-02T09:00:00Z"),
        FakeMessage::new("Bob", "Oldest", "2023-12-31T23:59:00Z"),
        FakeMessage::new("Carol", "Newest", "2024-05-10T08:30:00Z").unread(),
        FakeMessage::new("Dave", "Third", "2024-01-15T12:00:00Z"),
    ]
}

/// Unread with encoded words, long CJK and emoji subjects, and a `From` the
/// server could not parse.
fn varied_messages() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new(
            "=?UTF-8?B?0JDQu9C10LrRgdCw0L3QtNGA?=",
            "=?UTF-8?Q?Caf=C3=A9?= menu\r\n for the week ahead",
            "2024-11-17T14:05:00Z",
        )
        .unread(),
        FakeMessage::new(
            "山田太郎",
            "東京オフィス移転のお知らせ：新しい住所、引っ越しの日程、各部署の座席表、駐車場の利用方法、そして新しい会議室の予約手順について",
            "2024-11-16T09:00:00Z",
        ),
        FakeMessage::new(
            "Events Team",
            "🎉 Launch party on Friday 🍕🍺🍕🍺🍕🍺 for everyone on the team, families and friends welcome 🎈🎈",
            "2024-11-15T09:00:00Z",
        ),
        FakeMessage::new("", "", "2024-11-14T09:00:00Z")
            .unparsable_from("=?UTF-8?Q?Caf=C3=A9_Bot?= <broken"),
    ]
}

#[test]
fn shows_the_newest_messages_first_and_moves_the_selection() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);

    let screen = t
        .snapshot_after(|s| loaded(s) && !s.contains("Loading…"))
        .unwrap();
    insta::assert_snapshot!(screen);
    assert_eq!(selected_subject(&screen).as_deref(), Some("Newest"));

    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Second newest");
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Third");
    t.send(Key::Char('k')).unwrap();
    wait_selected(&mut t, "Second newest");
    // The last card is off screen, reached by scrolling.
    t.send(Key::Char('G')).unwrap();
    wait_selected(&mut t, "Oldest");
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('g')).unwrap();
    wait_selected(&mut t, "Newest");
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Down).unwrap();
    wait_selected(&mut t, "Second newest");
    t.send(Key::End).unwrap();
    wait_selected(&mut t, "Oldest");
    t.send(Key::Up).unwrap();
    wait_selected(&mut t, "Third");
    t.send(Key::Home).unwrap();
    wait_selected(&mut t, "Newest");
    quit(t);
}

// Scrolled into a group, its header stays on top, and the selected card
// stays whole below the headers; a Search, ranked by match, has none.
#[test]
fn heads_each_date_group_and_keeps_the_top_one_in_view() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    // Tall enough for Dave and Bob, not for Alice above them.
    let mut t = postal_with(&home, (80, 25), &[]);
    t.wait_until(loaded).unwrap();

    t.send(Key::Char('G')).unwrap();
    let screen = t
        .snapshot_after(|s| selected_subject(s).as_deref() == Some("Oldest"))
        .unwrap();
    let rows: Vec<_> = (0..9).map(|row| screen.row_text(row)).collect();
    assert!(rows[0].starts_with("┌─ 2024 ─"), "{screen}");
    assert!(rows[1].contains("Dave"), "{screen}");
    assert!(rows[4].starts_with("├─ 2023 ─"), "{screen}");
    assert!(rows[6].contains("Oldest"), "{screen}");

    t.send(Key::Char('/')).unwrap();
    t.send_str("Oldest").unwrap();
    let screen = t.snapshot_after(|s| !s.contains("Dave")).unwrap();
    assert!(!screen.contains("─ 2023 ─"), "{screen}");
    assert!(!screen.contains("─ 2024 ─"), "{screen}");
    escape(&mut t, |s| s.contains("Dave"));
    quit(t);
}

// Exactly tall enough for two cards and the rule between their groups, the
// list shows both; a row shorter, the selected card alone, its group named
// in the border and no rule above it.
#[test]
fn keeps_the_selected_card_whole_at_the_edge_of_fitting() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    for (rows, top) in [
        (21, ["┌─ 2024 ─", "│   ▄▄▄▄ Dave"]),
        (20, ["┌─ 2023 ─", "│   ▄▄▄▄ Bob"]),
    ] {
        let mut t = postal_with(&home, (80, rows), &[]);
        t.wait_until(loaded).unwrap();
        t.send(Key::Char('G')).unwrap();
        let screen = t
            .snapshot_after(|s| selected_subject(s).as_deref() == Some("Oldest"))
            .unwrap();
        assert!(screen.row_text(0).starts_with(top[0]), "{screen}");
        assert!(screen.row_text(1).starts_with(top[1]), "{screen}");
        assert!(screen.contains("Oldest"), "{screen}");
        quit(t);
    }
}

#[test]
fn changes_nothing_in_the_inbox_but_the_seen_flag() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(loaded).unwrap();
    quit(t);

    let commands = server.commands();
    for expected in ["SELECT \"INBOX\"", "UID SEARCH UNSEEN", FETCH] {
        assert!(commands.contains(&expected.to_owned()), "{commands:#?}");
    }

    // Selected so a Mark Read can be stored, and only that may change.
    for forbidden in ["EXPUNGE", "COPY", "MOVE", "APPEND", "UID COPY", "UID MOVE"] {
        assert!(
            !commands
                .iter()
                .any(|c| c.starts_with(&format!("{forbidden} ")) || c == forbidden),
            "sent {forbidden}: {commands:#?}"
        );
    }

    let mut stores = commands.iter().filter(|c| c.contains("STORE"));
    assert!(
        stores.all(|c| c.ends_with("FLAGS.SILENT (\\Seen)")),
        "{commands:#?}"
    );
}

fn five_hundred_and_three(unread_outside_the_window: bool) -> Vec<FakeMessage> {
    (0..502)
        .map(|i| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(i);
            let message =
                FakeMessage::new("Sender", &format!("Message {}", i + 1), &date.to_rfc3339());
            if unread_outside_the_window && i < 3 {
                message.unread()
            } else {
                message
            }
        })
        .chain([FakeMessage::new("Latest", "The very latest", "2024-06-01T00:00:00Z").unread()])
        .collect()
}

fn syncing(screen: &Screen) -> bool {
    screen.row_text(screen.rows() - 1).contains("syncing")
}

// The first sync shows its newest page while the older ones are still on
// the way, and takes no more than the newest 500 a page at a time.
#[test]
fn shows_the_first_page_while_the_rest_of_the_newest_500_comes() {
    let server = FakeImap::start(five_hundred_and_three(false));
    server.stall(Stall::Older);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.row_text(2).contains("The very latest") && syncing(s))
        .unwrap();
    // At the end of the first page, no Backfill races the pages to come.
    t.send(Key::Char('G')).unwrap();
    t.wait_until(|s| s.contains(" 50/")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    server.release();
    t.wait_until(|s| !syncing(s)).unwrap();
    quit(t);

    let fetches = server.sequence_fetches();
    let pages = (0..10).map(|page| match page {
        0 => FETCH.replace("1:*", "454:*"),
        _ => FETCH.replace("1:*", &format!("{}:{}", 454 - 50 * page, 503 - 50 * page)),
    });
    assert_eq!(fetches[..10], pages.collect::<Vec<_>>());
    // Only the Folder pass reaches below the 500, once they are in.
    let below = FETCH.replace("1:*", "1:3");
    assert!(fetches[10..].iter().all(|c| *c == below), "{fetches:#?}");
}

// A connection dropped during the first sync keeps the pages written: the
// next resync brings them up to date rather than fetching them again.
#[test]
fn a_dropped_first_sync_keeps_the_pages_written() {
    let server = FakeImap::start(five_hundred_and_three(false));
    server.stall(Stall::Older);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.row_text(2).contains("The very latest") && syncing(s))
        .unwrap();
    server.fail(Outage::Offline);
    server.release();
    server.recover();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.wait_until(|s| s.row_text(2).contains("The very latest"))
        .unwrap();
    quit(t);

    let fetches = server.sequence_fetches();
    let first = FETCH.replace("1:*", "454:*");
    assert_eq!(
        fetches.iter().filter(|c| **c == first).count(),
        1,
        "{fetches:#?}"
    );
}

#[test]
fn counts_unread_over_the_whole_inbox() {
    // The three oldest are Unread but outside the fetched window: a count
    // over the rows would say 1.
    let server = FakeImap::start(five_hundred_and_three(true));
    let home = Home::for_server(&server);
    // A sync longer than the Dwell would mark the newest Read.
    let mut t = postal_with(&home, (80, 25), &[("POSTAL_DWELL", "600")]);
    t.wait_until(loaded).unwrap();
    wait_picked(&mut t, "Inbox 4 / 503");
    quit(t);
}

#[test]
fn draws_cards_at_each_width() {
    let server = FakeImap::start(varied_messages());
    let home = Home::for_server(&server);
    // A later run shows the Cache before it starts to connect.
    let idling = |size| {
        server.forget_last_run();
        let t = postal_with(&home, size, &[]);
        wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
        t
    };
    for (name, cols) in [("width_100", 100), ("width_28", 28)] {
        let mut t = idling((cols, 32));
        let screen = t.snapshot_after(loaded).unwrap();
        insta::assert_snapshot!(name, screen);
        quit(t);
    }

    let mut t = idling((19, 14));
    // A Status that still shows is cut short, to end in an ellipsis.
    let screen = t
        .snapshot_after(|s| s.contains("terminal too small") && !s.contains("…"))
        .unwrap();
    insta::assert_snapshot!("width_19", screen);
    quit(t);
}

#[test]
fn shows_the_three_date_forms() {
    let today = Utc::now().date_naive();
    // 1 January shows as "1 Jan" under "January" only once it is older
    // than Last Week, which reaches back at most 13 days.
    if today.ordinal() <= 14 {
        return;
    }

    let server = FakeImap::start(vec![
        FakeMessage::new("Today", "Shows the time", &format!("{today}T00:01:00Z")),
        FakeMessage::new(
            "This year",
            "Shows day and month",
            &format!("{}-01-01T00:00:00Z", today.year()),
        ),
        FakeMessage::new("Older", "Shows the full date", "2024-11-17T12:00:00Z"),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    let screen = t.snapshot_after(loaded).unwrap();
    // The Preview's header names today, which the snapshot cannot hold; a
    // day of one digit is a column shorter, so both are taken at 16.
    let date = format!("{:>16}", today.format("%a, %-d %b %Y").to_string());
    let screen = screen
        .to_string()
        .replace(&date, &format!("{:>16}", "[today]"));
    insta::assert_snapshot!(screen);
    quit(t);
}

#[test]
fn shows_an_empty_inbox() {
    let server = FakeImap::start(Vec::new());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    let screen = t.snapshot_after(|s| s.contains("Inbox is empty")).unwrap();
    insta::assert_snapshot!(screen);
    quit(t);
    assert!(!server.commands().iter().any(|c| c.starts_with("FETCH")));
}

#[test]
fn ctrl_c_quits() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(loaded).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

#[test]
fn colours_unless_no_color_is_set() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);

    let mut t = postal(&home);
    let coloured = t.snapshot_after(loaded).unwrap();
    t.send(Key::Char('j')).unwrap();
    let moved = t
        .snapshot_after(|s| s.cell(1, 9).is_some_and(|c| !c.style().reverse))
        .unwrap();
    quit(t);
    let mut t = postal_with(&home, (80, 25), &[("NO_COLOR", "1")]);
    let plain = t.snapshot_after(loaded).unwrap();
    quit(t);

    let style = |s: &Screen, row, col| *s.cell(row, col).unwrap().style();
    let colour = |s: &Screen, row, col| style(s, row, col).fg;
    assert_eq!(colour(&coloured, 1, 9), termlens::Color::Indexed(4));
    // The selection keeps one colour; off it, the marker, sender, date and
    // title take accents. The date ends a column of padding short of the border.
    assert_eq!(colour(&coloured, 2, 2), termlens::Color::Indexed(4));
    assert_eq!(colour(&moved, 2, 2), termlens::Color::Indexed(3));
    assert_eq!(colour(&coloured, 4, 9), termlens::Color::Indexed(5));
    // The avatar is a tint of its own, whatever the palette.
    assert!(matches!(
        style(&coloured, 5, 5).bg,
        termlens::Color::Rgb(..)
    ));
    assert_eq!(colour(&coloured, 4, 77), termlens::Color::Indexed(6));
    let title = |s: &Screen| {
        (0..s.rows())
            .find(|&row| s.row_text(row).starts_with("┌ Inbox ·"))
            .unwrap()
    };
    assert_eq!(
        colour(&coloured, title(&coloured), 2),
        termlens::Color::Indexed(4)
    );
    for screen in [&coloured, &plain] {
        let newest = style(screen, 1, 9);
        assert!(newest.reverse, "the selection survives NO_COLOR");
        assert!(newest.bold, "the Unread card stays bold");
        assert_eq!(screen.cell(2, 2).unwrap().contents(), "●");
        assert!(style(screen, 0, 0).dim, "the border is muted");
        assert!(style(screen, title(screen), 2).bold, "the title is bold");
    }

    let plain_cells = (0..plain.rows()).flat_map(|r| (0..plain.cols()).map(move |c| (r, c)));
    for (row, col) in plain_cells {
        let style = plain.cell(row, col).unwrap().style();
        assert_eq!(style.fg, termlens::Color::Default, "colour at {row},{col}");
        assert_eq!(style.bg, termlens::Color::Default, "colour at {row},{col}");
    }
}

// A terminal that reports key releases sends two events a key; and a Ctrl
// chord is a key of its own. Neither moves the selection as `j` or `↓` does.
#[test]
fn a_key_release_and_a_ctrl_arrow_move_nothing() {
    let server = FakeImap::start(four_messages());
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(loaded).unwrap();
    wait_selected(&mut t, "Newest");

    // `j` released, then `↓` with Ctrl, as the kitty and xterm protocols write them.
    t.send_str("\x1b[106;1:3u").unwrap();
    t.send_str("\x1b[1;5B").unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains(" Help ")).unwrap();
    escape(&mut t, |s| !s.contains(" Help "));
    assert_eq!(selected_subject(&t.screen()).as_deref(), Some("Newest"));
    t.send(Key::Char('j')).unwrap();
    wait_selected(&mut t, "Second newest");
    quit(t);
}

// A subject too long for its card is cut short of the attachment mark.
#[test]
fn a_long_subject_stops_at_the_attachment_mark() {
    let server = FakeImap::start(vec![
        FakeMessage::new(
            "Ada",
            "Engine notes on the analytical engine and its numbers",
            "2024-04-01T09:00:00Z",
        )
        .body(FakeBody::multipart(
            "mixed",
            vec![
                FakeBody::plain("Bernoulli numbers for the engine"),
                FakeBody::file("application", "pdf").disposition_param("filename", "notes.pdf"),
            ],
        )),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal_with(&home, (50, 20), &[]);
    let screen = t.snapshot_after(loaded).unwrap();
    assert_eq!(
        screen.row_text(2),
        "│    AD  Engine notes on the analytical engin… + │",
        "{screen}"
    );
    quit(t);
}
