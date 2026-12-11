//! The TUI finds a newer Release, installs it as `update` asks and restarts
//! on it, through a fake releases page and a copy of Postal it may replace.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, thread, time::Duration};

use support::{
    fake_body::FakeBody,
    fake_codesign::FakeCodesign,
    fake_imap::{FakeImap, FakeMessage},
    fake_releases::{FakeReleases, archive_path},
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

/// A copy of Postal in a directory of its own, which a Release may replace.
struct Installed {
    dir: TempDir,
    codesign: FakeCodesign,
    notifier: Notifier,
}

impl Installed {
    fn new() -> Self {
        let installed = Self {
            dir: tempfile::tempdir().unwrap(),
            codesign: FakeCodesign::signed(),
            notifier: Notifier::new(),
        };

        fs::create_dir_all(installed.binary().parent().unwrap()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_postal"), installed.binary()).unwrap();
        installed
    }

    fn binary(&self) -> PathBuf {
        self.dir.path().join("bin/postal")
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

    t.send(Key::Char('I')).unwrap();

    t.wait_until(|s| s.contains("Postal 99.0.0 installed"))
        .unwrap();
    assert_eq!(installed.version(), "postal 99.0.0\n");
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

// The Release tab says what runs and what is out, and `install` chosen
// there installs the Release found at once.
#[test]
fn the_release_tab_shows_the_versions_and_installs_when_chosen() {
    let server = inbox();
    let home = home(&server, None);
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", &release());
    let installed = Installed::new();
    let mut t = installed.spawn(installed.terminal(&home, &releases));
    t.wait_until(|s| s.contains("99.0.0 out")).unwrap();

    t.send(Key::Char(',')).unwrap();
    // The Release tab is one before the last, Secrets.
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
