//! The TUI finds a newer Release, installs it as `update` asks and restarts
//! on it, through a fake releases page and a copy of Postal it may replace.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, thread, time::Duration};

use support::{
    fake_body::FakeBody,
    fake_codesign::FakeCodesign,
    fake_imap::{FakeImap, FakeMessage, Stall},
    fake_releases::{FakeReleases, archive_path, checksum_path},
    home::Home,
    notifier::Notifier,
    quit, wait_for,
};
use tempfile::TempDir;
use termlens::{Key, Terminal, TerminalBuilder};

const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// A Release that answers `--version` as 99.0.0 and otherwise runs this
/// build, so the TUI it restarts as is a real one.
fn release() -> String {
    format!(
        "#!/bin/sh\n[ \"$1\" = --version ] && {{ echo 'postal 99.0.0'; exit 0; }}\nexec '{}' \"$@\"\n",
        env!("CARGO_BIN_EXE_postal")
    )
}

fn inbox() -> FakeImap {
    FakeImap::start(vec![
        FakeMessage::new("Alice", "Weekly notes", "2024-03-02T09:00:00Z")
            .body(FakeBody::plain("Notes")),
    ])
}

/// A copy of Postal in a directory of its own, `bin` unless a package
/// manager put it elsewhere.
struct Installed {
    dir: TempDir,
    bin: &'static str,
    codesign: FakeCodesign,
    notifier: Notifier,
}

impl Installed {
    fn new() -> Self {
        Self::at("bin")
    }

    fn at(bin: &'static str) -> Self {
        let installed = Self {
            dir: tempfile::tempdir().unwrap(),
            bin,
            codesign: FakeCodesign::signed(),
            notifier: Notifier::new(),
        };

        fs::create_dir_all(installed.binary().parent().unwrap()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_postal"), installed.binary()).unwrap();
        installed
    }

    fn binary(&self) -> PathBuf {
        self.dir.path().join(self.bin).join("postal")
    }

    fn set_writable(&self, writable: bool) {
        let mode = if writable { 0o755 } else { 0o555 };
        let dir = self.dir.path().join(self.bin);
        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn version(&self) -> String {
        let output = std::process::Command::new(self.binary())
            .arg("--version")
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    fn terminal(&self, home: &Home, releases: &FakeReleases) -> TerminalBuilder {
        home.terminal()
            .size(100, 30)
            .env("PATH", self.notifier.path())
            .env("POSTAL_RELEASES_URL", releases.url())
            .env("POSTAL_CODESIGN", self.codesign.path())
            .env("MISE_DATA_DIR", self.dir.path().join("mise"))
    }

    fn spawn(&self, t: TerminalBuilder) -> Terminal {
        let mut t = t.spawn(self.binary().to_str().unwrap()).unwrap();
        t.wait_until(|s| s.contains("Weekly notes")).unwrap();
        t
    }
}

/// `config.toml` for `server`, with `update` set when given.
fn home(server: &FakeImap, update: Option<&str>) -> Home {
    let home = Home::for_server(server);
    if let Some(update) = update {
        let config = fs::read_to_string(home.config_path()).unwrap();
        fs::write(
            home.config_path(),
            format!("update = \"{update}\"\n{config}"),
        )
        .unwrap();
    }

    home
}

/// Once the TUI has asked for the latest Release, it is the running one
/// again, so the process a restart brings finds nothing more.
fn latest_is_running(releases: &FakeReleases) {
    wait_for(|| releases.paths().contains(&"/releases/latest".to_owned()));
    releases.publish_tag(&format!("v{RUNNING}"));
}

/// Longer than a plain Toast's three seconds.
fn outlast_a_toast() {
    thread::sleep(Duration::from_millis(3500));
}

// By default the TUI says a Release is out and installs it only on `I`,
// then restarts on it at once and says so until a key.
#[test]
fn i_installs_the_release_a_toast_offers_and_restarts_on_it() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    t.wait_until(|s| s.contains("99.0.0 out · I install"))
        .unwrap();
    assert_eq!(installed.version(), format!("postal {RUNNING}\n"));
    latest_is_running(&releases);
    outlast_a_toast();
    assert!(t.screen().contains("I install"), "{}", t.screen());

    t.send(Key::Char('I')).unwrap();

    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    assert_eq!(installed.version(), "postal 99.0.0\n");
    outlast_a_toast();
    assert!(t.screen().contains("installed"), "{}", t.screen());
    t.send(Key::Char('j')).unwrap();
    t.wait_until(|s| !s.contains("installed")).unwrap();
    quit(t);
}

// `install` puts the Release in place at once, and restarts on it only
// once the user has looked away for a while: the new process notifies
// as mail would while the terminal has no focus.
#[test]
fn install_restarts_on_the_release_once_the_user_is_away() {
    let server = inbox();
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let t = installed.terminal(&home, &releases).env("POSTAL_AWAY", "1");
    let mut t = installed.spawn(t);
    t.focus_in().unwrap();
    t.wait_until(|s| s.contains("99.0.0 installed · I restart"))
        .unwrap();
    latest_is_running(&releases);
    assert_eq!(installed.version(), "postal 99.0.0\n");
    thread::sleep(Duration::from_millis(1500));
    assert!(t.screen().contains("I restart"));

    t.focus_out().unwrap();

    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    assert_eq!(
        installed.notifier.wait_for(1),
        ["Postal | Release 99.0.0 installed"]
    );
    quit(t);
}

// The terminal need not report its focus again to the new process, which
// would notify a user who is looking at it.
#[test]
fn a_restart_in_a_terminal_with_focus_raises_no_notification() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    t.focus_in().unwrap();
    t.wait_until(|s| s.contains("99.0.0 out · I install"))
        .unwrap();
    latest_is_running(&releases);

    t.send(Key::Char('I')).unwrap();
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    // The notification is raised by a process of its own.
    thread::sleep(Duration::from_millis(1000));
    quit(t);
    assert_eq!(installed.notifier.notified(), [""; 0]);
}

/// Away from a terminal without focus, told by the time this returns.
fn go_away(t: &mut Terminal) {
    t.focus_out().unwrap();
    thread::sleep(Duration::from_millis(2500));
}

// A terminal that never reports focus has only the keys to go by: twice
// `POSTAL_AWAY` without one.
#[test]
fn without_focus_reports_a_restart_waits_for_the_keys_to_stop() {
    let server = inbox();
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let t = installed.terminal(&home, &releases).env("POSTAL_AWAY", "2");
    let mut t = installed.spawn(t);
    t.wait_until(|s| s.contains("99.0.0 installed · I restart"))
        .unwrap();
    latest_is_running(&releases);
    let connections = || {
        let commands = server.commands().into_iter();
        commands.filter(|c| c.starts_with("AUTHENTICATE")).count()
    };
    wait_for(|| connections() == 2);
    for _ in 0..20 {
        t.send(Key::Char('j')).unwrap();
        thread::sleep(Duration::from_millis(250));
    }

    thread::sleep(Duration::from_millis(2250));
    assert_eq!(connections(), 2);
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    quit(t);
}

#[test]
fn a_restart_waits_for_the_focus_to_be_gone_a_while() {
    let server = inbox();
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let t = installed.terminal(&home, &releases).env("POSTAL_AWAY", "3");
    let mut t = installed.spawn(t);
    t.focus_in().unwrap();
    t.wait_until(|s| s.contains("99.0.0 installed · I restart"))
        .unwrap();
    latest_is_running(&releases);
    t.focus_out().unwrap();
    thread::sleep(Duration::from_millis(1500));
    assert!(t.screen().contains("I restart"), "{}", t.screen());
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    quit(t);
}

fn answers(t: &mut Terminal) {
    // Longer than the work is looked at once more.
    thread::sleep(Duration::from_millis(500));
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("┌ Help ")).unwrap();
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| !s.contains("┌ Help ")).unwrap();
}

// Neither a slow check nor a slow download holds the screen, and `I` while
// one is under way waits for it rather than starting another.
#[test]
fn a_slow_release_holds_nothing_up_and_is_fetched_once() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    releases.stall("/releases/latest");
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    wait_for(|| releases.asked("/releases/latest") == 1);
    answers(&mut t);
    let archive = archive_path("v99.0.0");
    releases.stall(&archive);
    t.wait_until(|s| s.contains("99.0.0 out · I install"))
        .unwrap();
    latest_is_running(&releases);

    choose_in_update(&mut t, &home, Key::Char('j'), true);
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| !s.contains("Settings")).unwrap();
    wait_for(|| releases.asked(&archive) == 1);
    answers(&mut t);
    t.send(Key::Char('I')).unwrap();
    thread::sleep(Duration::from_millis(300));
    releases.release();
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(releases.asked(&archive), 1);
    quit(t);
}

/// Opens the Update tab, one before the last, and takes the value `key`
/// goes to.
fn choose_in_update(t: &mut Terminal, home: &Home, key: Key, installs: bool) {
    if !t.screen().contains("Settings") {
        t.send(Key::Char(',')).unwrap();
        t.send(Key::BackTab).unwrap();
        t.send(Key::BackTab).unwrap();
        t.wait_until(|s| s.contains(&format!("Release {RUNNING} ·")))
            .unwrap();
    }

    t.send(key).unwrap();
    t.send(Key::Enter).unwrap();
    // The default, `notify`, is left out of the file.
    wait_for(|| {
        let config = fs::read_to_string(home.config_path()).unwrap();
        config.contains("update = \"install\"") == installs
    });
}

// One in place already waits for the restart alone.
#[test]
fn install_chosen_again_fetches_nothing_more() {
    let server = inbox();
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    t.wait_until(|s| s.contains("99.0.0 installed · I restart"))
        .unwrap();
    choose_in_update(&mut t, &home, Key::Char('k'), false);
    choose_in_update(&mut t, &home, Key::Char('j'), true);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(releases.asked(&archive_path("v99.0.0")), 1);
    quit(t);
}

// The Release that runs is no news, and the next check is a day away.
#[test]
fn the_latest_release_running_is_asked_for_once_and_offered_never() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish_tag(&format!("v{RUNNING}"));
    let installed = Installed::new();
    let t = installed.spawn(installed.terminal(&home, &releases));
    wait_for(|| releases.asked("/releases/latest") == 1);
    thread::sleep(Duration::from_millis(1000));
    assert!(!t.screen().contains("I install"), "{}", t.screen());
    assert_eq!(releases.asked("/releases/latest"), 1);
    quit(t);
}

// A popup left open is what the user comes back to: the restart waits.
#[test]
fn a_restart_waits_for_an_open_popup() {
    let server = inbox();
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let t = installed.terminal(&home, &releases).env("POSTAL_AWAY", "1");
    let mut t = installed.spawn(t);
    t.focus_in().unwrap();
    t.wait_until(|s| s.contains("99.0.0 installed · I restart"))
        .unwrap();
    latest_is_running(&releases);

    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("┌ Help ")).unwrap();
    go_away(&mut t);
    assert!(t.screen().contains("┌ Help "), "{}", t.screen());

    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    quit(t);
}

// Cut off, a page of older Messages would be asked for from the start.
#[test]
fn a_restart_waits_for_a_backfill() {
    let older = (1..=700).map(|n| {
        let date = chrono::DateTime::UNIX_EPOCH + chrono::Duration::hours(n);
        FakeMessage::new("Sender", &format!("Message {n}"), &date.to_rfc3339())
    });
    let newest = FakeMessage::new("Alice", "Weekly notes", "2024-03-02T09:00:00Z");
    let server = FakeImap::start_left_alone(older.chain([newest]).collect());
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let t = installed.terminal(&home, &releases).env("POSTAL_AWAY", "1");
    let mut t = installed.spawn(t);
    t.focus_in().unwrap();
    t.wait_until(|s| s.contains(" 1/500 ") && s.contains("I restart"))
        .unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    latest_is_running(&releases);

    server.stall(Stall::Older);
    t.send(Key::Char('G')).unwrap();
    wait_for(|| {
        server
            .commands()
            .iter()
            .any(|c| c.starts_with("FETCH 1:201"))
    });
    go_away(&mut t);
    assert_eq!(installed.notifier.notified(), Vec::<String>::new());

    server.release();
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    quit(t);
}

// The link's Draft was written before the restart: composed again, it would
// be there twice.
#[test]
fn a_restart_does_not_compose_the_link_it_was_started_on_again() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let edited = home.xdg_config_home().join("edited");
    let t = installed
        .terminal(&home, &releases)
        .env(
            "EDITOR",
            format!("sh -c 'echo once >> {}'", edited.display()),
        )
        .arg("mailto:bob@example.com?subject=Plans");
    let mut t = installed.spawn(t);
    t.wait_until(|s| s.contains("99.0.0 out · I install"))
        .unwrap();
    latest_is_running(&releases);

    t.send(Key::Char('I')).unwrap();

    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    quit(t);
    assert_eq!(fs::read_to_string(edited).unwrap(), "once\n");
}

// A download may take longer than any other Toast lasts.
#[test]
fn installing_is_said_until_the_release_is_in() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    releases.stall(&archive_path("v99.0.0"));
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    t.wait_until(|s| s.contains("99.0.0 out · I install"))
        .unwrap();
    latest_is_running(&releases);

    t.send(Key::Char('I')).unwrap();
    t.wait_until(|s| s.contains("installing 99.0.0…")).unwrap();
    outlast_a_toast();
    assert!(t.screen().contains("installing 99.0.0…"), "{}", t.screen());
    releases.release();
    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    quit(t);
}

// An archive that fails its sha256 is said once and never fetched again,
// by this TUI or the next.
#[test]
fn a_release_failing_its_checksum_is_refused_for_good() {
    let server = inbox();
    let home = home(&server, Some("install"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    releases.break_checksum("v99.0.0");
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));

    t.wait_until(|s| s.contains("99.0.0 refused: it failed its checks"))
        .unwrap();
    let refused = home.xdg_state_home().join("postal/release-refused");
    assert_eq!(fs::read_to_string(refused).unwrap(), "99.0.0\n");
    assert_eq!(installed.version(), format!("postal {RUNNING}\n"));
    quit(t);

    let t = installed.spawn(installed.terminal(&home, &releases));
    wait_for(|| {
        releases
            .paths()
            .iter()
            .filter(|p| p.ends_with("latest"))
            .count()
            == 2
    });
    thread::sleep(Duration::from_millis(500));
    let fetched = releases.paths();
    assert_eq!(
        fetched
            .iter()
            .filter(|p| **p == archive_path("v99.0.0"))
            .count(),
        1
    );
    assert!(!t.screen().contains("99.0.0"));
    quit(t);
}

// A build `make install` put under cargo's bin, one in a directory Postal
// may not write to, or `update = "off"`: no request reaches GitHub.
#[test]
fn a_binary_postal_may_not_replace_or_off_checks_nothing() {
    let server = inbox();
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());

    let off = home(&server, Some("off"));
    let installed = Installed::new();
    let t = installed.spawn(installed.terminal(&off, &releases));
    thread::sleep(Duration::from_millis(500));
    quit(t);

    let home = home(&server, None);
    let cargo = Installed::new();
    let bin = cargo.dir.path().join(".cargo/bin");
    fs::create_dir_all(&bin).unwrap();
    fs::rename(cargo.binary(), bin.join("postal")).unwrap();
    let t = cargo
        .terminal(&home, &releases)
        .env("HOME", cargo.dir.path())
        .spawn(bin.join("postal").to_str().unwrap())
        .unwrap();
    let mut t = t;
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    thread::sleep(Duration::from_millis(500));
    quit(t);

    let read_only = Installed::new();
    let dir = read_only.binary().parent().unwrap().to_owned();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let t = read_only.spawn(read_only.terminal(&home, &releases));
    thread::sleep(Duration::from_millis(500));
    quit(t);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(releases.paths(), Vec::<String>::new());
}

// The Update tab says what runs and what is out, and `install` chosen
// there installs the Release found at once.
#[test]
fn the_update_tab_shows_the_versions_and_installs_when_chosen() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    t.wait_until(|s| s.contains("99.0.0 out")).unwrap();

    t.send(Key::Char(',')).unwrap();
    // The Update tab is one before the last, Secrets.
    t.send(Key::BackTab).unwrap();
    t.send(Key::BackTab).unwrap();
    t.wait_until(|s| s.contains(&format!("Release {RUNNING} · 99.0.0 out")))
        .unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Enter).unwrap();

    wait_for(|| installed.version() == "postal 99.0.0\n");
    assert!(
        fs::read_to_string(home.config_path())
            .unwrap()
            .contains("update = \"install\"")
    );
    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains("99.0.0 installed · I restart"))
        .unwrap();
    quit(t);
}

const CELLAR: &str = "Cellar/postal/0.1.0/bin";
const MISE: &str = "mise/installs/github-kryptamine-postal/0.1.0";
const NIX: &str = "nix/store/0c1x-postal-0.1.0/bin";
const A_DAY: Duration = Duration::from_hours(24);

// A package manager would lose track of a binary Postal replaced: the Toast
// names its command, and neither `I` nor `install` fetches a thing. Nix's store
// is read-only, which must not silence the check.
#[test]
fn a_managed_binary_is_left_to_the_command_a_toast_names() {
    let server = inbox();
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    releases.age(A_DAY);
    for (bin, update, manager, upgrade) in [
        (
            CELLAR,
            None,
            "Homebrew",
            "brew update && brew upgrade postal",
        ),
        (
            MISE,
            Some("install"),
            "mise",
            "mise upgrade github:kryptamine/postal",
        ),
        (
            NIX,
            None,
            "Nix",
            "nix profile upgrade postal, or update its flake input and rebuild",
        ),
    ] {
        let home = home(&server, update);
        let installed = Installed::at(bin);
        installed.set_writable(bin != NIX);
        let mut t = installed.spawn(installed.terminal(&home, &releases));
        t.wait_until(|s| s.contains(&format!("99.0.0 out · {upgrade}")))
            .unwrap();
        outlast_a_toast();
        assert!(t.screen().contains(upgrade), "{}", t.screen());

        t.send(Key::Char('I')).unwrap();
        t.wait_until(|s| !s.contains(upgrade)).unwrap();

        t.send(Key::Char(',')).unwrap();
        t.send(Key::BackTab).unwrap();
        t.send(Key::BackTab).unwrap();
        t.wait_until(|s| s.contains(&format!("Release {RUNNING} from {manager} · 99.0.0 out")))
            .unwrap();
        if update.is_some() {
            choose_in_update(&mut t, &home, Key::Char('k'), false);
        }

        choose_in_update(&mut t, &home, Key::Char('j'), true);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(releases.asked(&archive_path("v99.0.0")), 0);
        assert_eq!(installed.version(), format!("postal {RUNNING}\n"));
        quit(t);
        installed.set_writable(true);
    }
}

// The command would find nothing yet, as mise waits a day by default.
#[test]
fn a_managed_binary_hears_of_no_release_younger_than_a_day() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    releases.age(Duration::from_mins(24 * 60 - 5));
    let installed = Installed::at(MISE);
    let t = installed.spawn(installed.terminal(&home, &releases));
    wait_for(|| releases.asked(&checksum_path("v99.0.0")) == 1);
    thread::sleep(Duration::from_millis(1000));
    assert!(!t.screen().contains("99.0.0"), "{}", t.screen());
    quit(t);
}

#[test]
fn off_checks_nothing_for_a_managed_binary() {
    let server = inbox();
    let home = home(&server, Some("off"));
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    releases.age(A_DAY);
    let installed = Installed::at(MISE);
    let t = installed.spawn(installed.terminal(&home, &releases));
    thread::sleep(Duration::from_millis(500));
    quit(t);
    assert_eq!(releases.paths(), Vec::<String>::new());
}
