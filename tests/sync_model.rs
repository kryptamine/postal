//! Random sequences of Deletes, Archives, Moves and Undos in the TUI, with
//! another client changing the server and connections dropping between
//! them, checked against a model of which Folder holds each Message.

use crate::support;

use std::{
    collections::BTreeSet,
    fmt::Write as _,
    time::{Duration, Instant},
};

use support::{
    fake_body::FakeBody,
    fake_imap::{EMAIL, FakeImap, FakeMessage, INBOX, Outage},
    home::Home,
    picker::{move_rows, mover, picked, picker},
    quit, wait_for,
};
use termlens::{Key, Screen, Terminal};

const WORK: &str = "Work";
const ARCHIVE: &str = "Archive";
const TRASH: &str = "Trash";
const FOLDERS: [&str; 4] = [INBOX, WORK, ARCHIVE, TRASH];

/// The Message List's columns beside the Preview at 120 columns.
const LIST: usize = 42;

/// Steps a fixed seed takes in the suite.
const STEPS: usize = 60;

/// How long the server and the Cache get to settle after a step.
const SETTLE: Duration = Duration::from_secs(15);

/// `SplitMix64`: the same seed walks the same sequence on every machine.
struct Seeded(u64);

impl Seeded {
    const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap()).unwrap()
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

/// A Message as the model knows it. `born` orders the Message List, newest
/// last; `uid` bumps on every move, as the server's UID changes with it.
struct Mail {
    born: u32,
    uid: u32,
}

impl Mail {
    fn subject(&self) -> String {
        format!("Note {:03}", self.born)
    }
}

/// A move the TUI can undo: `uid` is the one the move gave the Message.
#[derive(Debug)]
struct Undo {
    born: u32,
    from: &'static str,
    to: &'static str,
    uid: u32,
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Show(&'static str),
    Delete,
    Archive,
    MoveTo(&'static str),
    Undo,
    Deliver(&'static str),
    Expunge(&'static str, usize),
    Relocate(&'static str, usize, &'static str),
    Reconnect,
}

struct Model {
    folders: [Vec<Mail>; 4],
    shown: &'static str,
    undo: Vec<Undo>,
    born: u32,
    uid: u32,
}

impl Model {
    fn folder(&mut self, name: &str) -> &mut Vec<Mail> {
        let at = FOLDERS.iter().position(|&f| f == name).unwrap();
        &mut self.folders[at]
    }

    fn held(&self, name: &str) -> &[Mail] {
        let at = FOLDERS.iter().position(|&f| f == name).unwrap();
        &self.folders[at]
    }

    fn mail(&mut self) -> Mail {
        self.born += 1;
        self.uid += 1;
        Mail {
            born: self.born,
            uid: self.uid,
        }
    }

    /// The Message the Message List selects after `g`: the newest.
    fn newest(&self, name: &str) -> Option<&Mail> {
        self.held(name).iter().max_by_key(|m| m.born)
    }

    /// Takes the Message at `at` out of `from` into `to` under a new UID,
    /// returning that UID.
    fn relocate(&mut self, from: &str, at: usize, to: &str) -> u32 {
        let mut mail = self.folder(from).remove(at);
        self.uid += 1;
        mail.uid = self.uid;
        let uid = mail.uid;
        self.folder(to).push(mail);
        uid
    }

    /// The TUI's move of the newest Message of the shown Folder to `to`.
    fn move_newest(&mut self, to: &'static str) {
        let from = self.shown;
        let newest = self.newest(from).unwrap().born;
        let at = self.held(from).iter().position(|m| m.born == newest);
        let uid = self.relocate(from, at.unwrap(), to);
        self.undo.push(Undo {
            born: newest,
            from,
            to,
            uid,
        });
    }

    /// An Undo moves back only a Message still where its move left it.
    fn undo(&mut self) {
        let Some(undo) = self.undo.pop() else {
            return;
        };

        let found = self
            .held(undo.to)
            .iter()
            .position(|m| m.born == undo.born && m.uid == undo.uid);
        if let Some(at) = found {
            self.relocate(undo.to, at, undo.from);
        }
    }

    fn apply(&mut self, step: Step) {
        match step {
            Step::Show(folder) => self.shown = folder,
            Step::Delete => self.move_newest(TRASH),
            Step::Archive => self.move_newest(ARCHIVE),
            Step::MoveTo(folder) => self.move_newest(folder),
            Step::Undo => self.undo(),
            Step::Deliver(folder) => {
                let mail = self.mail();
                self.folder(folder).push(mail);
            }
            Step::Expunge(folder, at) => {
                self.folder(folder).remove(at);
            }
            Step::Relocate(from, at, to) => {
                self.relocate(from, at, to);
            }
            Step::Reconnect => {}
        }
    }

    /// A step valid in this state, drawn from `seeded`.
    fn draw(&self, seeded: &mut Seeded) -> Step {
        let shown = self.shown;
        let any = !self.held(shown).is_empty();
        loop {
            let step = match seeded.below(12) {
                0 | 1 => Step::Show(seeded.pick(&FOLDERS)),
                2 | 3 if any && shown != TRASH => Step::Delete,
                4 if any && shown != ARCHIVE => Step::Archive,
                5 if any => {
                    let to = seeded.pick(&[INBOX, WORK]);
                    if to == shown {
                        continue;
                    }

                    Step::MoveTo(to)
                }
                6 | 7 if !self.undo.is_empty() => Step::Undo,
                8 => Step::Deliver(seeded.pick(&[INBOX, INBOX, WORK, ARCHIVE, TRASH])),
                9 => {
                    let from = seeded.pick(&FOLDERS);
                    let held = self.held(from).len();
                    if held == 0 {
                        continue;
                    }

                    Step::Expunge(from, seeded.below(held))
                }
                10 => {
                    let (from, to) = (seeded.pick(&FOLDERS), seeded.pick(&FOLDERS));
                    let held = self.held(from).len();
                    if held == 0 || from == to {
                        continue;
                    }

                    Step::Relocate(from, seeded.below(held), to)
                }
                11 => Step::Reconnect,
                _ => continue,
            };

            return step;
        }
    }

    fn subjects(&self, name: &str) -> BTreeSet<String> {
        self.held(name).iter().map(Mail::subject).collect()
    }
}

fn message(mail: &Mail) -> FakeMessage {
    let subject = mail.subject();
    let date = format!(
        "2024-03-{:02}T{:02}:00:00Z",
        1 + mail.born / 24,
        mail.born % 24
    );
    FakeMessage::new("Ann", &subject, &date).body(FakeBody::plain(&format!("Body of {subject}")))
}

/// The server and its Postal, with the model, seed and steps a failure
/// reports.
struct Run {
    seed: u64,
    model: Model,
    server: FakeImap,
    home: Home,
    t: Terminal,
    steps: Vec<Step>,
}

impl Run {
    /// Four Messages in the Inbox and one or two in each other Folder, on a
    /// server without Gmail's extensions.
    fn start(seed: u64) -> Self {
        let mut model = Model {
            folders: Default::default(),
            shown: INBOX,
            undo: Vec::new(),
            born: 0,
            uid: 0,
        };
        for (folder, count) in [(TRASH, 1), (ARCHIVE, 1), (WORK, 2), (INBOX, 4)] {
            for _ in 0..count {
                let mail = model.mail();
                model.folder(folder).push(mail);
            }
        }

        let server = FakeImap::start(model.held(INBOX).iter().map(message).collect());
        server.without_gmail();
        for (folder, attributes) in [
            (WORK, &[][..]),
            (ARCHIVE, &["\\Archive"]),
            (TRASH, &["\\Trash"]),
        ] {
            let held = model.held(folder).iter().map(message).collect();
            server.add_folder(folder, attributes, held);
        }

        let home = Home::for_server(&server);
        let mut t = home
            .terminal()
            .size(120, 30)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap();
        let newest = model.newest(INBOX).unwrap().subject();
        t.wait_until(|s| s.contains(&format!("Body of {newest}")))
            .unwrap();
        wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
        Self {
            seed,
            model,
            server,
            home,
            t,
            steps: Vec::new(),
        }
    }

    fn walk(&mut self, steps: usize) {
        let mut seeded = Seeded(self.seed);
        for _ in 0..steps {
            let step = self.model.draw(&mut seeded);
            self.steps.push(step);
            self.take(step);
            self.model.apply(step);
            self.settle();
        }

        for folder in FOLDERS {
            self.steps.push(Step::Show(folder));
            self.show(folder);
            self.model.apply(Step::Show(folder));
            self.settle();
        }
    }

    fn take(&mut self, step: Step) {
        match step {
            Step::Show(folder) => self.show(folder),
            Step::Delete => self.on_newest(Key::Backspace),
            Step::Archive => self.on_newest(Key::Char('e')),
            Step::MoveTo(folder) => self.move_to(folder),
            Step::Undo => {
                self.t.send(Key::Char('u')).unwrap();
                self.handled();
            }
            Step::Deliver(folder) => {
                let mail = Mail {
                    born: self.model.born + 1,
                    uid: 0,
                };
                self.server.deliver_to(folder, message(&mail));
            }
            Step::Expunge(folder, at) => {
                let uid = self.uid_of(folder, at);
                self.server.take(folder, uid);
            }
            Step::Relocate(from, at, to) => {
                let uid = self.uid_of(from, at);
                let taken = self.server.take(from, uid);
                self.server.deliver_to(to, taken);
            }
            Step::Reconnect => {
                self.server.fail(Outage::Offline);
                self.server.recover();
            }
        }
    }

    /// The server's UID of the model's Message at `at` in `folder`.
    fn uid_of(&self, folder: &str, at: usize) -> u32 {
        let subject = self.model.held(folder)[at].subject();
        let listing = self.server.listing(folder);
        listing.into_iter().find(|(_, s)| *s == subject).unwrap().0
    }

    /// Selects the newest Message of the shown Folder, then sends `key`.
    fn on_newest(&mut self, key: Key) {
        self.select_newest();
        self.t.send(key).unwrap();
        self.handled();
    }

    /// Returns once the TUI has handled every key sent before: it takes keys
    /// in order, so the help it opens last means the rest were read. A step
    /// that changes nothing on the server would settle before its key.
    fn handled(&mut self) {
        self.t.send(Key::Char('?')).unwrap();
        let help = |s: &Screen| s.contains(" Help ") && s.contains("esc close");
        self.t.wait_until(help).unwrap();
        self.t.send(Key::Esc).unwrap();
        self.t.wait_until(|s| !help(s)).unwrap();
    }

    fn select_newest(&mut self) {
        let newest = self.model.newest(self.model.shown).unwrap().subject();
        let leads = |s: &Screen| first_listed(s).is_some_and(|row| row.contains(&newest));
        let previewed = format!("Subject {newest}");
        // A `g` sent before the row is drawn selects the row below, and the
        // selection stays on it once the newer one arrives above.
        for _ in 0..5 {
            if self.t.wait_until(leads).is_err() {
                self.fail(&format!("the Message List never led with {newest}"));
            }

            self.t.send(Key::Char('g')).unwrap();
            let selected = |s: &Screen| leads(s) && s.contains(&previewed);
            if self
                .t
                .wait_until_for(selected, Duration::from_secs(1))
                .is_ok()
            {
                return;
            }
        }

        self.fail(&format!("{newest} was never selected"));
    }

    fn move_to(&mut self, folder: &'static str) {
        self.select_newest();
        let query = folder.to_lowercase();
        self.t.send(Key::Char('m')).unwrap();
        self.t.wait_until(|s| !mover(s).is_empty()).unwrap();
        self.t.send_str(&query).unwrap();
        let label = label(folder);
        self.t
            .snapshot_after(|s| {
                mover(s).first().is_some_and(|q| q.ends_with(&query))
                    && move_rows(s).first().is_some_and(|r| r.starts_with(label))
            })
            .unwrap();
        self.t.send(Key::Enter).unwrap();
        self.handled();
    }

    fn show(&mut self, folder: &'static str) {
        let query = folder.to_lowercase();
        self.t.send(Key::Char('f')).unwrap();
        self.t.wait_until(|s| !picker(s).is_empty()).unwrap();
        self.t.send_str(&query).unwrap();
        let label = label(folder);
        self.t
            .snapshot_after(|s| {
                picker(s).first().is_some_and(|q| q.ends_with(&query))
                    && picked(s).first().is_some_and(|r| r.starts_with(label))
            })
            .unwrap();
        self.t.send(Key::Enter).unwrap();
        let title = format!("┌ {label} ");
        if self
            .t
            .wait_until(|s| s.row_text(0).contains(&title))
            .is_err()
        {
            self.fail(&format!("{label} never showed"));
        }
    }

    /// Waits until every Folder on the server holds what the model says, and
    /// the Cache holds the shown Folder as the server does, nothing pending.
    fn settle(&self) {
        let deadline = Instant::now() + SETTLE;
        loop {
            match self.diverged() {
                None => return,
                Some(why) if Instant::now() > deadline => self.fail(&why),
                Some(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn diverged(&self) -> Option<String> {
        for folder in FOLDERS {
            let server: BTreeSet<_> = self
                .server
                .listing(folder)
                .into_iter()
                .map(|m| m.1)
                .collect();
            let model = self.model.subjects(folder);
            if server != model {
                return Some(format!(
                    "the server's {folder} holds {server:?}, the model's {model:?}"
                ));
            }
        }

        let shown = self.model.shown;
        let server: BTreeSet<_> = self.server.listing(shown).into_iter().collect();
        let cache = cached(&self.home, shown);
        if server != cache {
            return Some(format!(
                "the Cache's {shown} holds {cache:?}, the server's {server:?}"
            ));
        }

        let pending = pending(&self.home);
        (pending > 0).then(|| format!("{pending} moves or flag changes still pending"))
    }

    fn fail(&self, why: &str) -> ! {
        let mut report = format!("seed {}: {why}\nsteps:\n", self.seed);
        for (n, step) in self.steps.iter().enumerate() {
            writeln!(report, "  {:2}. {step:?}", n + 1).unwrap();
        }

        writeln!(report, "undo stack: {:?}", self.model.undo).unwrap();
        let screen = self.t.screen();
        panic!("{report}{screen}");
    }

    fn finish(self) {
        quit(self.t);
    }
}

/// The Folder's label in the picker and the title.
fn label(folder: &str) -> &str {
    if folder == INBOX { "Inbox" } else { folder }
}

/// The topmost row of the Message List naming a Message.
fn first_listed(screen: &Screen) -> Option<String> {
    (1..screen.rows())
        .map(|row| screen.row_text(row).chars().take(LIST).collect::<String>())
        .find(|row| row.contains("Note "))
}

/// The UID and subject of each row the Cache holds in `folder`.
fn cached(home: &Home, folder: &str) -> BTreeSet<(u32, String)> {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache.busy_timeout(Duration::from_secs(5)).unwrap();
    let mut statement = cache
        .prepare("SELECT uid, subject FROM message WHERE account = ?1 AND mailbox = ?2")
        .unwrap();
    let rows = statement.query_map([EMAIL, folder], |row| Ok((row.get(0)?, row.get(1)?)));
    rows.unwrap().map(Result::unwrap).collect()
}

/// Moves the server has yet to make as wanted, and flag changes it has yet
/// to acknowledge.
fn pending(home: &Home) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    cache.busy_timeout(Duration::from_secs(5)).unwrap();
    cache
        .query_row(
            "SELECT (SELECT count(*) FROM moved WHERE want_away != at_away)
                  + (SELECT count(*) FROM flag_change)",
            [],
            |row| row.get(0),
        )
        .unwrap()
}

fn walk(seed: u64, steps: usize) {
    let mut run = Run::start(seed);
    run.walk(steps);
    run.finish();
}

#[test]
fn the_cache_follows_the_server_through_sequence_1() {
    walk(1, STEPS);
}

#[test]
fn the_cache_follows_the_server_through_sequence_2() {
    walk(2, STEPS);
}

#[test]
fn the_cache_follows_the_server_through_sequence_3() {
    walk(3, STEPS);
}

// Explores past the fixed seeds: `POSTAL_SYNC_SEED=7 POSTAL_SYNC_STEPS=60
// cargo nextest run --run-ignored only sync_model`.
#[test]
#[ignore = "explores a seed from the environment"]
fn the_cache_follows_the_server_through_the_sequence_given() {
    let var = |name, default: &str| std::env::var(name).unwrap_or_else(|_| default.to_owned());
    let seed = var("POSTAL_SYNC_SEED", "1").parse().unwrap();
    let steps = var("POSTAL_SYNC_STEPS", "60").parse().unwrap();
    walk(seed, steps);
}
