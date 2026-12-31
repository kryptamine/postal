use crate::support;

use std::{
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use support::{
    fake_codesign::FakeCodesign,
    fake_releases::{FakeReleases, archive_path, checksum_path},
};
use tempfile::TempDir;

const RUNNING: &str = env!("CARGO_PKG_VERSION");
const NEW: &str = "#!/bin/sh\necho 'postal 99.0.0'\n";

/// A copy of postal at `bin` under a throwaway `$HOME`: `bin` as the
/// install script leaves it, or `.cargo/bin` as `make install` does.
struct Installed {
    home: TempDir,
    bin: &'static str,
    codesign: FakeCodesign,
}

impl Installed {
    fn at(bin: &'static str) -> Self {
        let installed = Self {
            home: tempfile::tempdir().unwrap(),
            bin,
            codesign: FakeCodesign::signed(),
        };

        fs::create_dir_all(installed.bin_dir()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_postal"), installed.binary()).unwrap();
        installed
    }

    fn bin_dir(&self) -> PathBuf {
        self.home.path().join(self.bin)
    }

    fn binary(&self) -> PathBuf {
        self.bin_dir().join("postal")
    }

    fn update(&self, releases: &FakeReleases) -> Output {
        self.update_from(&releases.url())
    }

    fn update_from(&self, url: &str) -> Output {
        self.command(&self.binary(), url).output().unwrap()
    }

    /// `postal update`, started as `binary`.
    fn command(&self, binary: &Path, url: &str) -> Command {
        let mut command = Command::new(binary);
        command
            .arg("update")
            .env_clear()
            .envs(support::home::coverage())
            .env("HOME", self.home.path())
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("POSTAL_RELEASES_URL", url)
            .env("POSTAL_CODESIGN", self.codesign.path());
        command
    }

    fn version(&self) -> String {
        let output = Command::new(self.binary())
            .arg("--version")
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }

    /// The release `postal update` will never install again.
    fn refused(&self) -> Option<String> {
        let path = self.home.path().join(".local/state/postal/release-refused");
        fs::read_to_string(path).ok()
    }

    /// The names in the binary's directory, so a test sees what an update left behind.
    fn left(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.bin_dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Asserts the update failed saying `why`, and left the binary as it was.
    fn assert_kept(&self, output: &Output, why: &str) {
        assert!(!output.status.success(), "{output:?}");
        let stderr = String::from_utf8(output.stderr.clone()).unwrap();
        assert!(stderr.contains(why), "{output:?}");
        assert_eq!(self.version(), format!("postal {RUNNING}\n"));
        assert_eq!(self.left(), ["postal"]);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

// A user of the install script gets the latest release in place, without the script.
#[test]
fn update_replaces_the_binary_with_the_latest_release() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        stdout(&output),
        format!("postal {RUNNING} updated to 99.0.0\n")
    );
    assert_eq!(installed.version(), "postal 99.0.0\n");
    assert_eq!(installed.left(), ["postal"]);
    assert_eq!(
        releases.paths(),
        [
            "/releases/latest".to_owned(),
            archive_path("v99.0.0"),
            checksum_path("v99.0.0"),
        ]
    );
}

// Running update on the latest release downloads nothing and keeps the binary.
#[test]
fn update_on_the_latest_release_changes_nothing() {
    let releases = FakeReleases::start();
    releases.publish_tag(&format!("v{RUNNING}"));
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        stdout(&output),
        format!("postal {RUNNING} is the latest release\n")
    );
    assert_eq!(installed.version(), format!("postal {RUNNING}\n"));
    assert_eq!(releases.paths(), ["/releases/latest"]);
}

// A release with no archive for this target sends the user to a build from source.
#[test]
fn update_without_an_archive_for_this_target_keeps_the_binary() {
    let releases = FakeReleases::start();
    releases.publish_tag("v99.0.0");
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    installed.assert_kept(&output, "build from source");
}

// An archive altered on the way never replaces the binary that works.
#[test]
fn update_refuses_an_archive_that_fails_its_checksum() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    releases.break_checksum("v99.0.0");
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    installed.assert_kept(&output, "does not match its sha256");
}

// A release whose archive was altered once is not fetched again, even
// once its files look right: the next download could be the altered one.
#[test]
fn update_never_tries_a_refused_release_again() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    releases.break_checksum("v99.0.0");
    let installed = Installed::at("bin");
    installed.assert_kept(&installed.update(&releases), "does not match its sha256");
    assert_eq!(installed.refused().as_deref(), Some("99.0.0\n"));

    releases.publish("v99.0.0", NEW);
    let output = installed.update(&releases);

    installed.assert_kept(&output, "release 99.0.0 failed its checks before");
    let fetched = releases.paths();
    assert_eq!(
        fetched
            .iter()
            .filter(|p| *p == &archive_path("v99.0.0"))
            .count(),
        1
    );
}

// On macOS a release must carry Postal's Developer ID: a matching sha256
// only says the archive is the one the releases page serves.
#[cfg(target_os = "macos")]
#[test]
fn update_refuses_a_release_signed_by_someone_else() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    let mut installed = Installed::at("bin");
    installed.codesign = FakeCodesign::foreign();

    let output = installed.update(&releases);

    installed.assert_kept(&output, "is not signed by Postal's developer");
    assert_eq!(installed.refused().as_deref(), Some("99.0.0\n"));
}

// Its sha256 holds, so only `tar` can tell: a file it never wrote must not
// be what the update fails on.
#[test]
fn update_says_when_the_archive_does_not_unpack() {
    let releases = FakeReleases::start();
    releases.publish_archive("v99.0.0", b"no archive".to_vec());
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    installed.assert_kept(&output, "tar could not unpack");
}

// A release built for another machine, or broken, is caught before the swap.
#[test]
fn update_keeps_the_binary_when_the_release_does_not_run() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", "#!/bin/sh\nexit 1\n");
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    installed.assert_kept(&output, "does not run here");
}

// A release that runs but names another version is not the one expected.
#[test]
fn update_keeps_the_binary_when_the_release_names_another_version() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", "#!/bin/sh\necho 'postal 98.0.0'\n");
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    installed.assert_kept(&output, "does not run here");
}

// A real archive is megabytes: the download cap must not cut one short.
#[test]
fn update_takes_an_archive_of_megabytes() {
    let releases = FakeReleases::start();
    // Noise, so gzip leaves the archive about as large as the script.
    let mut state = 1_u64;
    let noise: String = (0..1_000_000)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            char::from(b'a' + u8::try_from(state >> 59).unwrap())
        })
        .collect();
    releases.publish("v99.0.0", &format!("{NEW}# {noise}\n"));
    let installed = Installed::at("bin");

    let output = installed.update(&releases);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(installed.version(), "postal 99.0.0\n");
}

// A build from source belongs to cargo: replacing it would hide the checkout's changes.
#[test]
fn update_leaves_a_cargo_install_to_cargo() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    let installed = Installed::at(".cargo/bin");

    let output = installed.update(&releases);

    installed.assert_kept(&output, "git pull && make install");
    assert_eq!(releases.paths(), Vec::<String>::new());
}

// Homebrew would go on reporting the version it installed, and undo the
// change at its next upgrade.
#[test]
fn update_leaves_a_homebrew_install_to_homebrew() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    let installed = Installed::at("homebrew/Cellar/postal/0.1.0/bin");
    let link = installed.home.path().join("postal");
    symlink(installed.binary(), &link).unwrap();

    let output = installed.command(&link, &releases.url()).output().unwrap();

    installed.assert_kept(
        &output,
        "is Homebrew's; update it with: brew update && brew upgrade postal",
    );
    assert_eq!(releases.paths(), Vec::<String>::new());
}

// The store is read-only: an update would download the release only to fail
// to write it.
#[test]
fn update_leaves_a_nix_install_to_nix() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    let installed = Installed::at("nix/store/0c1x-postal-0.1.0/bin");

    let output = installed.update(&releases);

    installed.assert_kept(
        &output,
        "is Nix's; update it with: nix profile upgrade postal, or update its flake input and rebuild",
    );
    assert_eq!(releases.paths(), Vec::<String>::new());
}

// mise keeps its tools in one of four places, by its own variables, which
// Postal may not see.
#[test]
fn update_leaves_a_mise_install_to_mise() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    for (bin, variable) in [
        (".local/share/mise/installs/postal/0.1.0", None),
        (
            "xdg/mise/installs/postal/0.1.0",
            Some(("XDG_DATA_HOME", "xdg")),
        ),
        (
            "data/installs/postal/0.1.0",
            Some(("MISE_DATA_DIR", "data")),
        ),
        ("tools/installs/github-kryptamine-postal/0.1.0", None),
        ("tools/postal/0.1.0", Some(("MISE_INSTALLS_DIR", "tools"))),
    ] {
        let installed = Installed::at(bin);
        let mut command = installed.command(&installed.binary(), &releases.url());
        if let Some((name, dir)) = variable {
            command.env(name, installed.home.path().join(dir));
        }

        let output = command.output().unwrap();

        installed.assert_kept(
            &output,
            "is mise's; update it with: mise upgrade github:kryptamine/postal",
        );
    }

    assert_eq!(releases.paths(), Vec::<String>::new());
}

// The install script's default place lies beside mise's, and is not mise's.
#[test]
fn update_replaces_a_script_install_where_mise_is_used_too() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    let installed = Installed::at(".local/bin");
    fs::create_dir_all(installed.home.path().join(".local/share/mise/installs")).unwrap();

    let output = installed.update(&releases);

    assert!(output.status.success(), "{output:?}");
    assert_eq!(installed.version(), "postal 99.0.0\n");
}

// Half of mise's `installs/<tool named postal>/` is no sign of mise: such a
// binary taken for mise's would never be updated.
#[test]
fn update_replaces_an_install_that_only_resembles_mises() {
    let releases = FakeReleases::start();
    releases.publish("v99.0.0", NEW);
    for bin in ["installs/mail/0.1.0", "opt/postal/0.1.0/bin"] {
        let installed = Installed::at(bin);

        let output = installed.update(&releases);

        assert!(output.status.success(), "{bin}: {output:?}");
        assert_eq!(installed.version(), "postal 99.0.0\n", "{bin}");
    }
}

// Offline, the error names what Postal could not fetch, not a bare socket error.
#[test]
fn update_without_the_network_says_what_it_could_not_fetch() {
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", closed.local_addr().unwrap());
    drop(closed);
    let installed = Installed::at("bin");

    let output = installed.update_from(&url);

    installed.assert_kept(&output, &format!("fetching {url}/latest failed"));
}
