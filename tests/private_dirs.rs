//! Postal's directories hold the mail, its log and the secrets, so other
//! users of the machine must not read them.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use support::{
    fake_imap::{FakeImap, FakeMessage},
    home::Home,
    quit,
};

fn mode(dir: &Path) -> u32 {
    fs::metadata(dir).unwrap().permissions().mode() & 0o777
}

// A directory an earlier release made readable by everyone is closed too.
#[test]
fn every_directory_is_the_owners_alone() {
    let server = FakeImap::start(vec![FakeMessage::new(
        "Alice",
        "Hello",
        "2024-03-02T09:00:00Z",
    )]);
    let home = Home::for_server(&server);
    let config = home.config_path().parent().unwrap().to_owned();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o755)).unwrap();
    let mut t = home.terminal().spawn(env!("CARGO_BIN_EXE_postal")).unwrap();
    t.wait_until(|s| s.contains("Hello")).unwrap();
    quit(t);

    let dirs = [
        config,
        home.xdg_state_home().join("postal"),
        home.xdg_cache_home().join("postal"),
        home.xdg_data_home().join("postal"),
    ];
    for dir in dirs {
        assert_eq!(mode(&dir), 0o700, "{}", dir.display());
    }
}
