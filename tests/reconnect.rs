//! Losing the server and getting it back: the backoff, its countdown in the
//! status slot, and the resync after every reconnect.

use crate::support;

use std::{
    fs,
    io::Read,
    net::{Ipv4Addr, TcpListener},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use support::{
    fake_body::FakeBody,
    fake_imap::{EMAIL, FakeImap, FakeMessage, Outage, Refusal, Stall},
    fake_oauth,
    home::Home,
    picker::{picked, picker},
    quit,
    screen::hint_line,
    wait_for,
};
use termlens::{Color, Key, Screen, Terminal};

const YELLOW: Color = Color::Indexed(3);

fn postal(home: &Home) -> Terminal {
    home.terminal()
        .size(100, 20)
        .timeout(Duration::from_secs(15))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn idles(server: &FakeImap) -> usize {
    server.commands().iter().filter(|c| *c == "IDLE").count()
}

fn idling(server: &FakeImap, home: &Home) -> Terminal {
    let t = postal(home);
    wait_for(|| idles(server) > 0);
    t
}

/// The status slot's text and whether it is drawn in yellow; `None` when
/// the hint line does not show `text`.
fn status(screen: &Screen, text: &str) -> Option<(String, bool)> {
    let line = hint_line(screen);
    let (before, from) = line.split_at(line.find(text)?);
    let column = before.chars().count();
    let yellow = screen
        .cell(screen.rows() - 1, u16::try_from(column).unwrap())
        .is_some_and(|cell| cell.style().fg == YELLOW);
    Some((from.trim_end().to_owned(), yellow))
}

fn countdown(screen: &Screen) -> Option<u64> {
    let line = hint_line(screen);
    let (_, rest) = line.split_once("retry in ")?;
    rest.split('s').next()?.parse().ok()
}

fn two_messages() -> Vec<FakeMessage> {
    vec![
        FakeMessage::new("Ada", "Older", "2024-11-17T09:00:00Z")
            .body(FakeBody::plain("Older body")),
        FakeMessage::new("Bob", "Newer", "2024-11-18T09:00:00Z")
            .body(FakeBody::plain("Newer body")),
    ]
}

fn log(home: &Home) -> String {
    fs::read_to_string(home.log_path()).unwrap()
}

#[test]
fn a_dropped_connection_counts_down_then_recovers_and_resyncs() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.wait_until(|s| s.contains("Newer body")).unwrap();

    server.fail(Outage::Offline);
    let screen = t
        .snapshot_after(|s| status(s, "offline · retry in").is_some())
        .unwrap();
    let (text, yellow) = status(&screen, "offline").unwrap();
    assert!(yellow, "{screen}");
    let first = countdown(&screen).unwrap();
    assert!(first <= 60, "{text}");

    // Refused again, the backoff grows past the first wait.
    t.wait_until(|s| countdown(s).is_some_and(|n| n >= 2))
        .unwrap();
    // The stale Message List stays usable.
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| s.contains("Older body") && s.contains(" 2/2 "))
        .unwrap();

    server.deliver(FakeMessage::new(
        "Cyd",
        "Missed while away",
        "2024-11-19T09:00:00Z",
    ));
    server.clear_commands();
    server.recover();
    let screen = t
        .snapshot_after(|s| s.contains("Missed while away") && status(s, "retry").is_none())
        .unwrap();
    wait_for(|| idles(&server) > 0);
    quit(t);

    assert!(!hint_line(&screen).contains("offline"), "{screen}");
    // Only the idling connection selects; the bodies one examines on its
    // own backoff, in no order against IDLE.
    let commands = server.commands();
    let select = commands.iter().position(|c| c.starts_with("SELECT"));
    let idle = commands.iter().position(|c| c == "IDLE");
    assert!(select.is_some() && select < idle, "{commands:#?}");
    let log = log(&home);
    assert!(
        log.lines()
            .any(|l| l.contains("WARN") && l.contains("retrying in")),
        "{log}"
    );
}

/// The CPU time the process `pid` has used so far.
#[cfg(target_os = "macos")]
fn cpu_time(pid: u32) -> Duration {
    let output = Command::new("ps")
        .args(["-o", "time=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let time = String::from_utf8(output.stdout).unwrap();
    let (minutes, seconds) = time.trim().split_once(':').unwrap();
    Duration::from_secs(minutes.parse::<u64>().unwrap() * 60)
        + Duration::from_secs_f64(seconds.parse().unwrap())
}

/// The CPU time the process `pid` has used so far. Linux `ps` counts whole
/// seconds, too coarse here: utime and stime come in clock ticks.
#[cfg(target_os = "linux")]
fn cpu_time(pid: u32) -> Duration {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    // The command name may hold spaces; the fields after it do not.
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    let output = Command::new("getconf").arg("CLK_TCK").output().unwrap();
    let per_second: u64 = String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    Duration::from_millis(ticks * 1000 / per_second)
}

/// The wait of each reconnect the log names, in milliseconds, in order.
fn waits(log: &str) -> Vec<u64> {
    log.lines()
        .filter_map(|line| line.split_once("retrying in ")?.1.strip_suffix(" ms"))
        .map(|ms| ms.parse().unwrap())
        .collect()
}

// The countdown redraws on its own, a second at a time, down to 1 and
// never to 0; it sleeps between ticks rather than redrawing at once.
#[test]
fn the_countdown_ticks_down_each_second_without_spinning() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.fail(Outage::Offline);
    t.wait_until(|s| countdown(s).is_some_and(|n| n >= 3))
        .unwrap();
    let pid = t.pid().unwrap();
    let (start, used) = (Instant::now(), cpu_time(pid));
    let mut seen = Vec::new();
    while seen.last() != Some(&1) && start.elapsed() < Duration::from_secs(5) {
        let shown = countdown(&t.screen());
        if shown.is_some() && seen.last() != shown.as_ref() {
            seen.extend(shown);
        }

        thread::sleep(Duration::from_millis(50));
    }

    let spent = cpu_time(pid).saturating_sub(used);
    let elapsed = start.elapsed();
    quit(t);
    assert!(seen.len() >= 3, "{seen:?}");
    assert!(seen.windows(2).all(|w| w[1] + 1 == w[0]), "{seen:?}");
    assert!(spent < elapsed / 4, "{spent:?} of CPU in {elapsed:?}");
}

// Clients cut off together must not return together: each wait is cut by
// a random part of up to a quarter.
#[test]
fn the_waits_between_reconnects_are_cut_at_random() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let t = idling(&server, &home);

    server.fail(Outage::Offline);
    wait_for(|| waits(&log(&home)).len() >= 4);
    quit(t);
    let waits = waits(&log(&home));
    assert!(waits.iter().all(|&ms| ms <= 2000), "{waits:?}");
    assert!(
        waits.iter().any(|&ms| ms != 1000 && ms != 2000),
        "{waits:?}"
    );
}

// A connection that went live starts the backoff over: the next outage
// waits a second, not what the last one had grown to.
#[test]
fn a_connection_back_live_waits_a_second_after_the_next_drop() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.fail(Outage::Offline);
    t.wait_until(|s| countdown(s).is_some_and(|n| n >= 3))
        .unwrap();
    server.clear_commands();
    server.recover();
    t.wait_until(|s| status(s, "retry").is_none()).unwrap();
    wait_for(|| idles(&server) > 0);
    let before = waits(&log(&home)).len();

    server.fail(Outage::Offline);
    wait_for(|| waits(&log(&home)).len() > before);
    quit(t);
    let after = &waits(&log(&home))[before..];
    assert!(after.iter().all(|&ms| ms <= 1000), "{after:?}");
}

// Gmail greets with `BYE [UNAVAILABLE]` while a backend is down: that is
// the server's trouble, not the network's.
#[test]
fn a_bye_shows_server_busy_and_is_logged() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.fail(Outage::Bye);
    let screen = t
        .snapshot_after(|s| status(s, "server busy · retry in").is_some())
        .unwrap();
    server.recover();
    t.wait_until(|s| status(s, "retry").is_none()).unwrap();
    quit(t);

    let (_, yellow) = status(&screen, "server busy").unwrap();
    assert!(yellow, "{screen}");
    let log = log(&home);
    assert!(
        log.lines()
            .any(|l| l.contains("WARN") && l.contains("BYE") && l.contains("UNAVAILABLE")),
        "{log}"
    );
}

// A Folder the server will not open for now is still there: dropping it
// as gone would lose its rows from the Cache and leave it.
#[test]
fn a_folder_the_server_is_too_busy_to_open_is_retried_not_dropped() {
    let server = FakeImap::start(two_messages());
    let work = FakeMessage::new("Dan", "Work plans", "2024-11-16T09:00:00Z");
    server.add_folder("Work", &[], vec![work]);
    server.refuse(Refusal::Open("Work"));
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    t.send_str("work").unwrap();
    t.wait_until(|s| picked(s).first().is_some_and(|f| f.starts_with("Work")))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| status(s, "server busy · retry in").is_some())
        .unwrap();

    server.accept();
    t.wait_until(|s| s.contains("Work plans") && status(s, "retry").is_none())
        .unwrap();
    quit(t);
    assert!(!log(&home).contains("is gone"), "{}", log(&home));
}

#[test]
fn a_throttled_login_shows_server_busy() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.fail(Outage::Throttled);
    t.wait_until(|s| status(s, "server busy · retry in").is_some())
        .unwrap();
    server.recover();
    t.wait_until(|s| status(s, "retry").is_none()).unwrap();
    quit(t);

    let log = log(&home);
    assert!(
        log.lines()
            .any(|l| l.contains("WARN") && l.contains("THROTTLED")),
        "{log}"
    );
}

// A command the server refused, where nothing handles the refusal, ended
// Postal; a fresh connection starts over instead.
#[test]
fn a_refused_command_reconnects_instead_of_quitting() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.refuse(Refusal::Fetch);
    // The fetch of it after IDLE announces it is the refused command.
    server.deliver(FakeMessage::new("Cyd", "Arrived", "2024-11-19T09:00:00Z"));
    t.wait_until(|s| status(s, "error · retry in").is_some())
        .unwrap();
    server.accept();
    t.wait_until(|s| s.contains("Arrived") && status(s, "retry").is_none())
        .unwrap();
    quit(t);

    let log = log(&home);
    assert!(
        log.lines()
            .any(|l| l.contains("WARN") && l.contains("Internal error")),
        "{log}"
    );
}

// async-imap read a refused `UID SEARCH` as one matching nothing, so the
// Unread count after a new Message fell to 0 without a word.
#[test]
fn a_refused_search_is_retried_not_read_as_matching_nothing() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.refuse(Refusal::Search);
    server.deliver(FakeMessage::new("Cyd", "Arrived", "2024-11-19T09:00:00Z"));
    t.wait_until(|s| status(s, "error · retry in").is_some())
        .unwrap();
    server.accept();
    t.wait_until(|s| s.contains("Arrived") && status(s, "retry").is_none())
        .unwrap();
    quit(t);
}

// Starting without a network must not end Postal: the Cache is shown and
// the sync keeps trying.
#[test]
fn starting_offline_shows_the_cache_and_keeps_trying() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    quit(idling(&server, &home));

    server.fail(Outage::Offline);
    let mut t = postal(&home);
    t.wait_until(|s| s.contains("Newer") && status(s, "offline · retry in").is_some())
        .unwrap();
    server.recover();
    t.wait_until(|s| status(s, "retry").is_none()).unwrap();
    wait_for(|| idles(&server) > 1);
    quit(t);
}

#[test]
fn the_status_says_connecting_then_syncing_dimmed() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    server.stall(Stall::Greeting);
    let mut t = postal(&home);
    let connecting = t
        .snapshot_after(|s| status(s, "connecting…").is_some())
        .unwrap();

    server.stall(Stall::Fetch);
    let syncing = t
        .snapshot_after(|s| status(s, "syncing 0/2").is_some())
        .unwrap();
    server.release();
    t.wait_until(|s| s.contains("Newer") && status(s, "syncing").is_none())
        .unwrap();
    quit(t);

    for (screen, text) in [(&connecting, "connecting…"), (&syncing, "syncing")] {
        let line = hint_line(screen);
        let column = line.split_once(text).unwrap().0.chars().count();
        let cell = screen
            .cell(screen.rows() - 1, u16::try_from(column).unwrap())
            .unwrap();
        assert!(cell.style().dim, "{screen}");
        assert_eq!(cell.style().fg, Color::Default, "{screen}");
    }
}

// ^r cuts the backoff short for both connections, the sync's and the
// body connection's, each reconnecting before its countdown ends.
#[test]
fn ctrl_r_while_offline_reconnects_at_once() {
    let server = FakeImap::start(two_messages());
    let home = Home::for_server(&server);
    let mut t = idling(&server, &home);

    server.fail(Outage::Offline);
    t.wait_until(|s| countdown(s).is_some_and(|n| n >= 3))
        .unwrap();
    server.recover();
    let pressed = Instant::now();
    t.send(Key::Ctrl('r')).unwrap();
    let kicked = || {
        log(&home)
            .matches("a refresh was asked: reconnecting")
            .count()
    };
    wait_for(|| kicked() == 2);
    t.wait_until(|s| countdown(s).is_none()).unwrap();
    let waited = pressed.elapsed();
    quit(t);
    assert!(waited < Duration::from_secs(2), "{waited:?}");
}

/// A server that takes connections and never says a word: the port, and
/// how many connections Postal has hung up on.
fn silent() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let dropped = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&dropped);
    thread::spawn(move || {
        for mut stream in listener.incoming().map_while(Result::ok) {
            let counted = Arc::clone(&counted);
            thread::spawn(move || {
                while stream.read(&mut [0; 64]).is_ok_and(|read| read > 0) {}
                counted.fetch_add(1, Ordering::SeqCst);
            });
        }
    });

    (port, dropped)
}

// A server that accepts and never greets would hold the Account at
// Connecting for good: the connection is given up and tried again.
#[test]
fn a_server_that_never_greets_is_given_up_on_and_retried() {
    let (port, dropped) = silent();
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\nhost = \"127.0.0.1\"\nport = {port}\ntls = false\n\n[secrets]\nstore = \"file\"\n{}",
        fake_oauth::shared().config()
    ));
    let t = home
        .terminal()
        .size(100, 20)
        .env("POSTAL_IMAP_PATIENCE", "1")
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    wait_for(|| dropped.load(Ordering::SeqCst) > 0);
    quit(t);
}
