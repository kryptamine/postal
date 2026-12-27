//! `*` stars a Message and takes the Star off, through the fake server's
//! `UID STORE` of `\Flagged`, and the Stars set on another device.

use crate::support;

use support::{
    card, escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, INBOX, Outage},
    home::Home,
    picker::{picked, picker, show_until},
    postal, quit,
    screen::{hint_line, list},
    wait_for,
};
use termlens::{Key, Screen, Terminal};

const STAR: &str = "+FLAGS.SILENT (\\Flagged)";
const UNSTAR: &str = "-FLAGS.SILENT (\\Flagged)";

fn message(sender: &'static str, subject: &str, date: &str) -> FakeMessage {
    FakeMessage::new(sender, subject, date).body(FakeBody::plain(&format!("Body of {subject}")))
}

fn three() -> Vec<FakeMessage> {
    vec![
        message("Alice", "Oldest", "2024-03-01T09:00:00Z"),
        message("Bob", "Middle", "2024-03-02T09:00:00Z"),
        message("Carol", "Newest", "2024-03-03T09:00:00Z"),
    ]
}

fn thread() -> [FakeMessage; 2] {
    [
        message("Alice", "Plans", "2024-03-01T09:00:00Z").in_thread(0),
        message("Bob", "Re: Plans", "2024-03-02T09:00:00Z").in_thread(0),
    ]
}

fn stores(server: &FakeImap) -> Vec<String> {
    server
        .commands()
        .into_iter()
        .filter(|c| c.starts_with("UID STORE"))
        .collect()
}

/// Whether the card naming `sender` shows the Star; `None` when no card on
/// screen names it.
fn starred(screen: &Screen, sender: &str) -> Option<bool> {
    let row = card::row_of(screen, sender)?;
    Some(card::starred(screen, row))
}

/// Started on the newest Message's Preview, with the sync idling.
fn ready(server: &FakeImap, home: &Home, newest: &str) -> Terminal {
    let mut t = postal(home);
    t.wait_until(|s| s.contains(&format!("Body of {newest}")))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t
}

#[test]
fn a_star_shows_at_once_and_a_second_press_takes_it_off() {
    let server = FakeImap::start(three());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");

    t.send(Key::Char('*')).unwrap();
    let screen = t
        .snapshot_after(|s| starred(s, "Carol") == Some(true) && hint_line(s).contains("starred"))
        .unwrap();
    assert_eq!(starred(&screen, "Bob"), Some(false), "{screen}");
    let uid = FIRST_UID + 2;
    wait_for(|| server.starred(INBOX, uid));

    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Carol") == Some(false) && hint_line(s).contains("unstarred"))
        .unwrap();
    wait_for(|| !server.starred(INBOX, uid));
    quit(t);
    assert_eq!(
        stores(&server),
        [
            format!("UID STORE {uid} {STAR}"),
            format!("UID STORE {uid} {UNSTAR}")
        ]
    );
}

// A list too narrow for avatars has the Star under the other marks.
#[test]
fn a_card_without_an_avatar_shows_its_star() {
    let mut messages = three();
    messages[2].starred = true;
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(35, 30)
        .env("POSTAL_DWELL", "600")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    let screen = t
        .snapshot_after(|s| starred(s, "Carol") == Some(true))
        .unwrap();
    assert!(!card::avatars(&screen), "{screen}");
    assert_eq!(starred(&screen, "Bob"), Some(false), "{screen}");
    quit(t);
}

#[test]
fn a_star_set_on_another_device_shows_while_idling_and_after_a_restart() {
    let server = FakeImap::start(three());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.set_starred(FIRST_UID + 1, true);
    t.wait_until(|s| starred(s, "Bob") == Some(true)).unwrap();
    quit(t);

    server.set_starred(FIRST_UID + 1, false);
    server.set_starred(FIRST_UID, true);
    let mut t = postal(&home);
    t.wait_until(|s| starred(s, "Alice") == Some(true) && starred(s, "Bob") == Some(false))
        .unwrap();
    quit(t);
    assert!(stores(&server).is_empty(), "{:?}", stores(&server));
}

// The Message starred in the Message List is the newest, but the one the
// Star is on need not be: a press has to find it.
#[test]
fn a_press_on_a_thread_takes_the_star_off_an_older_message() {
    let [first, second] = thread();
    let server = FakeImap::start(vec![first.starred(), second]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Re: Plans");
    t.wait_until(|s| starred(s, "Bob") == Some(true)).unwrap();

    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Bob") == Some(false)).unwrap();
    wait_for(|| !server.starred(INBOX, FIRST_UID));
    quit(t);
    assert_eq!(stores(&server), [format!("UID STORE {FIRST_UID} {UNSTAR}")]);
}

#[test]
fn reading_stars_the_message_at_the_cursor() {
    let [first, second] = thread();
    let server = FakeImap::start(vec![first, second.starred()]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Re: Plans");
    t.send(Key::Enter).unwrap();
    // Alice's is folded to one line, Bob's unfolded under its header.
    let line = |s: &Screen, text: &str| {
        let row = card::row_of(s, text)?;
        Some(s.row_text(row).contains("★ "))
    };
    t.wait_until(|s| {
        s.row_text(0).contains(" 2/2 ")
            && line(s, "From    Bob") == Some(true)
            && line(s, "Body of Plans") == Some(false)
    })
    .unwrap();

    t.send(Key::Char('p')).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 1/2 ")).unwrap();
    t.send(Key::Char('*')).unwrap();
    wait_for(|| server.starred(INBOX, FIRST_UID));
    t.wait_until(|s| line(s, "Alice  ") == Some(true) || line(s, "From    Alice") == Some(true))
        .unwrap();
    assert!(server.starred(INBOX, FIRST_UID + 1));

    t.send(Key::Char('*')).unwrap();
    wait_for(|| !server.starred(INBOX, FIRST_UID));
    quit(t);
    assert!(server.starred(INBOX, FIRST_UID + 1));
}

#[test]
fn picks_are_starred_where_they_lack_one_and_cleared_once_all_have_it() {
    let mut messages = three();
    messages[1].starred = true;
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    let all = |s: &Screen, is: bool| {
        ["Alice", "Bob", "Carol"]
            .iter()
            .all(|name| starred(s, name) == Some(is))
    };

    t.send_str("JJ").unwrap();
    t.wait_until(|s| hint_line(s).contains("3 picked")).unwrap();
    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| all(s, true) && hint_line(s).contains("3 starred"))
        .unwrap();
    wait_for(|| stores(&server).len() == 1);

    t.send_str("KK").unwrap();
    t.wait_until(|s| hint_line(s).contains("3 picked")).unwrap();
    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| all(s, false) && hint_line(s).contains("3 unstarred"))
        .unwrap();
    wait_for(|| stores(&server).len() == 2);
    quit(t);
    let (first, last) = (FIRST_UID, FIRST_UID + 2);
    assert_eq!(
        stores(&server),
        [
            format!("UID STORE {first},{last} {STAR}"),
            format!("UID STORE {first},{},{last} {UNSTAR}", first + 1)
        ]
    );
}

// The resync after a restart must not put the server's older flag back.
#[test]
fn a_star_made_offline_reaches_the_server_on_the_next_run() {
    let server = FakeImap::start(three());
    let home = Home::for_server(&server);
    quit(ready(&server, &home, "Newest"));
    server.set_seen(FIRST_UID + 2, false);
    server.fail(Outage::Offline);

    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Body of Newest")).unwrap();
    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Carol") == Some(true)).unwrap();
    quit(t);
    assert!(!server.starred(INBOX, FIRST_UID + 2));

    server.recover();
    let mut t = postal(&home);
    wait_for(|| server.starred(INBOX, FIRST_UID + 2));
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    let screen = t.snapshot_after(|s| s.contains("Newest")).unwrap();
    quit(t);
    assert_eq!(starred(&screen, "Carol"), Some(true), "{screen}");
}

// Gmail shares the flag between a Message's labels: the copy the Cache
// holds under another one is starred before that Folder is read again.
#[test]
fn a_star_shows_on_the_copy_in_another_folder() {
    let server = FakeImap::start(three());
    server.add_all_mail("[Gmail]/All Mail");
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    show_until(&mut t, "all mail", " All Mail · ", "Body of Newest");
    show_until(&mut t, "inbox", " Inbox · ", "Body of Newest");
    t.wait_until(|s| list(s).contains("Middle")).unwrap();
    server.fail(Outage::Offline);
    t.wait_until(|s| s.contains("offline")).unwrap();

    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Carol") == Some(true)).unwrap();
    show_until(&mut t, "all mail", " All Mail · ", "Body of Newest");
    let screen = t.snapshot_after(|_| true).unwrap();
    assert_eq!(starred(&screen, "Carol"), Some(true), "{screen}");
    quit(t);
}

// Dropped at once, a Star taken off by mistake could not be put back.
#[test]
fn a_match_whose_star_is_taken_off_stays_in_the_search() {
    let mut messages = three();
    messages[1].starred = true;
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    t.send(Key::Char('/')).unwrap();
    t.send_str("is:starred").unwrap();
    t.wait_until(|s| list(s).contains("Middle") && !list(s).contains("Newest"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Bob") == Some(false)).unwrap();
    wait_for(|| !server.starred(INBOX, FIRST_UID + 1));

    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Bob") == Some(true)).unwrap();
    wait_for(|| server.starred(INBOX, FIRST_UID + 1));
    quit(t);
}

// The Star took columns the date was measured against, so on some widths
// starring a Message hid its date, and on narrower ones showed nothing.
#[test]
fn a_star_leaves_the_date_and_shows_without_one() {
    let mut messages = three();
    messages[2].starred = true;
    let server = FakeImap::start(messages);
    let home = Home::for_server(&server);
    let mut dated = Vec::new();
    for cols in [50, 55, 56, 57, 58, 59, 60] {
        let mut t = home
            .terminal()
            .size(cols, 30)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap();
        let header = |s: &Screen| {
            let row = card::row_of(s, "From    Carol")?;
            Some(s.row_text(row))
        };
        t.wait_until(|s| header(s).is_some()).unwrap();
        for sender in ["Bob", "Carol"] {
            let key = if sender == "Bob" { 'j' } else { 'k' };
            t.send(Key::Char(key)).unwrap();
            let from = format!("From    {sender}");
            let screen = t.snapshot_after(|s| s.contains(&from)).unwrap();
            let row = screen.row_text(card::row_of(&screen, &from).unwrap());
            assert_eq!(row.contains('★'), sender == "Carol", "{screen}");
            dated.push((cols, sender, row.contains("Mar 2024")));
        }

        quit(t);
    }

    for pair in dated.chunks(2) {
        assert_eq!(pair[0].2, pair[1].2, "{dated:?}");
    }

    assert!(!dated[0].2 && dated[dated.len() - 1].2, "{dated:?}");
}

// Alice's older Message holds the Star of her Thread with Bob: starring the
// rest must not add one to Bob's.
#[test]
fn picks_leave_a_thread_with_a_star_on_an_older_message_as_it_is() {
    let [first, second] = thread();
    let [third, fourth] = [
        message("Dave", "Trip", "2024-03-03T09:00:00Z").in_thread(1),
        message("Erin", "Re: Trip", "2024-03-04T09:00:00Z").in_thread(1),
    ];
    let server = FakeImap::start(vec![first.starred(), second, third, fourth]);
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Re: Trip");
    t.send(Key::Char('J')).unwrap();
    t.wait_until(|s| hint_line(s).contains("2 picked")).unwrap();
    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| hint_line(s).contains("2 starred"))
        .unwrap();
    wait_for(|| !stores(&server).is_empty());
    quit(t);
    assert_eq!(
        stores(&server),
        [format!("UID STORE {} {STAR}", FIRST_UID + 3)]
    );
}

// Offline, so the counts are the Cache's own and not the server's.
#[test]
fn unread_moves_the_folders_count_and_a_star_does_not() {
    let server = FakeImap::start(three());
    let home = Home::for_server(&server);
    let mut t = ready(&server, &home, "Newest");
    server.fail(Outage::Offline);
    t.wait_until(|s| s.contains("offline")).unwrap();
    let inbox = |t: &mut Terminal| {
        t.send(Key::Char('f')).unwrap();
        let shown = |s: &Screen| picked(s).into_iter().find(|r| r.starts_with("Inbox"));
        let screen = t.snapshot_after(|s| shown(s).is_some()).unwrap();
        escape(t, |s| picker(s).is_empty());
        shown(&screen).unwrap()
    };

    let before = inbox(&mut t);
    t.send(Key::Char('*')).unwrap();
    t.wait_until(|s| starred(s, "Carol") == Some(true)).unwrap();
    assert_eq!(inbox(&mut t), before);

    t.send(Key::Char('U')).unwrap();
    t.wait_until(|s| hint_line(s).contains("marked Unread"))
        .unwrap();
    assert_eq!(inbox(&mut t), "Inbox 1 / 3");
    quit(t);
}
