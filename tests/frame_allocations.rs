//! ADR 0001: a frame in steady state does not allocate. Built only with the
//! `alloc-count` feature, which makes the binary log allocations per frame.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

mod support;

use std::{fs, time::Duration};

use support::{
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage},
    home::Home,
    wait_for,
};
use termlens::{Key, MouseButton, Screen, Scroll, Terminal};

// More than the window of cards read around the selection at 20 rows
// (ADR 0022), so scrolling crosses it.
const MESSAGES: i64 = 60;

fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(80, 20)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Read and Unread Messages, with subjects and Snippets long enough to be
/// cut; every other one is HTML, drawn in the rendered View's colours.
fn messages() -> Vec<FakeMessage> {
    (0..MESSAGES)
        .map(|i| {
            let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::days(19_000 + i);
            let subject =
                format!("Message {i} about a topic that needs far more room than a card has");
            let snippet = format!("The Snippet of {subject}, also cut");
            let body = if i % 2 == 0 {
                FakeBody::plain(&snippet)
            } else {
                FakeBody::text(
                    "html",
                    "7bit",
                    format!(
                        "<table><tr><td style=\"background:#1a73e8;color:#fff;\
                         border:1px solid #ccc;padding:10px\">{snippet}</td></tr></table>"
                    ),
                )
            };

            let message = FakeMessage::new("Sender", &subject, &date.to_rfc3339()).body(body);
            // The oldest stays read: a Dwell on it would mark it mid-count.
            if i % 3 == 1 {
                message.unread()
            } else {
                message
            }
        })
        .collect()
}

/// A server of `messages`, each with Labels: too many for its card, one of
/// them too long for it, or a lone one.
fn labelled() -> FakeImap {
    let server = FakeImap::start(messages());
    let labels = [
        "Payments/Hosting",
        "A Label too long for any card here to show whole",
        "Trips",
    ];
    for label in labels {
        server.add_folder(label, &[], Vec::new());
    }

    for i in 0..u32::try_from(MESSAGES).unwrap() {
        let shown = match i % 3 {
            0 => &labels[..],
            1 => &labels[1..2],
            _ => &labels[2..],
        };

        for label in shown {
            server.label(FIRST_UID + i, label);
        }
    }

    server
}

/// Allocations per frame logged so far.
fn frames(home: &Home) -> Vec<u64> {
    fs::read_to_string(home.log_path())
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("frame drawn"))
        .map(|line| {
            let (_, count) = line.split_once("allocations=").unwrap();
            count.split_whitespace().next().unwrap().parse().unwrap()
        })
        .collect()
}

/// Quits, then checks no frame past the first `warm` allocated; a failure
/// shows the log's end, to tell what drew the frame that did.
fn quit_with_steady_frames(mut t: Terminal, home: &Home, warm: usize) {
    t.send(Key::Char('q')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    let steady = frames(home).split_off(warm);
    let log = fs::read_to_string(home.log_path()).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    let tail = lines[lines.len().saturating_sub(40)..].join("\n");
    assert!(steady.iter().all(|&n| n == 0), "{steady:?}\n{tail}");
}

/// The frames logged once no new one has come for a while, and past a
/// Dwell, so a Mark Read of the row stopped on is drawn before.
fn settled_frames(home: &Home) -> Vec<u64> {
    std::thread::sleep(Duration::from_millis(1100));
    let mut seen = frames(home);
    loop {
        std::thread::sleep(Duration::from_millis(300));
        let now = frames(home);
        if now.len() == seen.len() {
            return now;
        }

        seen = now;
    }
}

/// Bodies the index pass has read so far, by its log.
fn indexed(home: &Home) -> usize {
    fs::read_to_string(home.log_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once("indexed ")?.1.split_once(" bodies"))
        .map(|(count, _)| count.parse::<usize>().unwrap())
        .sum()
}

/// The selection's place in the Preview's title, as (row, rows).
fn position(screen: &Screen) -> (usize, usize) {
    (0..screen.rows())
        .flat_map(|row| {
            let text = screen.row_text(row);
            text.split(' ')
                .filter_map(|word| {
                    let (at, count) = word.split_once('/')?;
                    Some((at.parse().ok()?, count.parse().ok()?))
                })
                .collect::<Vec<_>>()
        })
        .next()
        .unwrap()
}

/// Moves one row and waits for that row's Preview: scrolling on without
/// waiting fetches only the bodies of the rows it stops on.
fn step(t: &mut Terminal, key: Key) {
    let (at, count) = position(&t.screen());
    let next = if key == Key::Char('j') {
        (at + 1).min(count)
    } else {
        at.saturating_sub(1).max(1)
    };

    t.send(key).unwrap();
    t.wait_until(|s| position(s) == (next, count) && !s.contains("Loading…"))
        .unwrap();
}

/// Down past the last card and back up, over the Message List, then a notch
/// over the Preview below it; returns how many frames it draws.
fn wheel(t: &mut Terminal) -> usize {
    let rows = usize::try_from(MESSAGES).unwrap();
    for direction in [Scroll::Down, Scroll::Up] {
        for _ in 0..rows {
            t.scroll(5, 3, direction).unwrap();
        }

        t.scroll(5, 16, direction).unwrap();
    }

    2 * rows + 2
}

#[test]
fn scrolling_the_whole_list_from_the_cache_allocates_nothing_per_frame() {
    let server = labelled();
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.send(Key::Char('q')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    server.forget_last_run();
    let mut t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    let loading = settled_frames(&home);
    // Reading the whole Cache allocates: proof the count is live.
    assert!(loading.iter().any(|&n| n > 0), "{loading:?}");

    // Fetching and rendering a Preview allocates; showing one already
    // rendered must not. The way down fetches every body, and the way back
    // renders the neighbours each stop left behind.
    let rows = usize::try_from(MESSAGES).unwrap();
    let down = vec![Key::Char('j'); rows];
    let up = vec![Key::Char('k'); rows];
    for keys in [&down, &up] {
        for &key in keys {
            step(&mut t, key);
        }

        settled_frames(&home);
    }

    // The window the wheel reads its cards into grows once.
    wheel(&mut t);
    settled_frames(&home);
    let warm = frames(&home);
    let wheeled = wheel(&mut t);
    let back = [
        Key::Char('k'),
        Key::Ctrl('d'),
        Key::PageDown,
        Key::Ctrl('u'),
        Key::PageUp,
        Key::Char('G'),
        Key::Char('g'),
        Key::Char('?'),
        Key::Char('j'),
        Key::Char('?'),
        Key::Char('x'),
    ];
    for &key in &down {
        t.send(key).unwrap();
    }

    // Past a second idle: chrono rereads the time zone after one, allocating.
    std::thread::sleep(Duration::from_millis(1100));
    for &key in &back {
        t.send(key).unwrap();
    }

    let keys = wheeled + down.len() + back.len();
    wait_for(|| frames(&home).len() >= warm.len() + keys);
    quit_with_steady_frames(t, &home, warm.len());
}

// ADR 0001 exempts typing a Query, not moving through what it matched:
// the highlights are drawn from buffers kept between frames.
#[test]
fn scrolling_a_narrowed_list_allocates_nothing_per_frame() {
    let server = labelled();
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.wait_until(|s| s.contains("also cut")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("message 1").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(s.rows() - 1).contains("/message 1  "))
        .unwrap();

    let rows = usize::try_from(MESSAGES).unwrap();
    let down = vec![Key::Char('j'); rows];
    let up = vec![Key::Char('k'); rows];
    // Twice: the windows of cards begin elsewhere the second time, and the
    // buffers they reuse grow once to the longest Labels they meet.
    for keys in [&down, &up, &down, &up] {
        for &key in keys {
            step(&mut t, key);
        }

        settled_frames(&home);
    }

    // Each batch the index pass reads redraws the list from the Cache.
    wait_for(|| indexed(&home) >= rows);
    settled_frames(&home);
    let warm = frames(&home);
    for &key in down.iter().chain(&up) {
        t.send(key).unwrap();
    }

    let keys = down.len() + up.len();
    wait_for(|| frames(&home).len() >= warm.len() + keys);
    quit_with_steady_frames(t, &home, warm.len());
}

// Reading what a Highlight covers off the cells drawn, not off a copy.
#[test]
fn a_highlight_allocates_nothing_per_frame() {
    let server = labelled();
    let home = Home::for_server(&server);
    let mut t = postal(&home);
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.wait_until(|s| s.contains(" · 1/")).unwrap();
    settled_frames(&home);
    let reversed = |s: &Screen| {
        let cells = (0..s.rows()).flat_map(|row| (0..s.cols()).map(move |col| (row, col)));
        let cells = cells.filter_map(|(row, col)| s.cell(row, col));
        cells.filter(|cell| cell.style().reverse).count()
    };

    let row = (0..t.screen().rows())
        .find(|&row| t.screen().row_text(row).contains("From    "))
        .unwrap();
    t.drag(MouseButton::Left, 2, row, 60, 18).unwrap();
    t.wait_until(|s| reversed(s) > 40).unwrap();
    // Past the Toast, and the Dwell that marks the Message read.
    std::thread::sleep(Duration::from_secs(4));
    settled_frames(&home);
    t.scroll(5, 16, Scroll::Down).unwrap();
    let warm = settled_frames(&home).len();
    for _ in 0..10 {
        t.scroll(5, 16, Scroll::Down).unwrap();
        t.scroll(5, 16, Scroll::Up).unwrap();
    }

    wait_for(|| frames(&home).len() >= warm + 20);
    assert!(reversed(&t.screen()) > 40, "{}", t.screen());
    quit_with_steady_frames(t, &home, warm);
}
