use crate::support;

use std::{fs, os::unix::fs::PermissionsExt, process::Output};

use support::home::Home;

fn postal(home: &Home) -> Output {
    home.command(env!("CARGO_BIN_EXE_postal")).output().unwrap()
}

/// Runs Postal and returns its stderr, asserting it failed before drawing anything.
fn failure(home: &Home) -> String {
    let output = postal(home);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty(), "drew a screen: {output:?}");
    String::from_utf8(output.stderr).unwrap()
}

const VALID_HEAD: &str = "email = \"me@example.com\"\n";

#[test]
fn a_syntax_error_names_the_path_and_line() {
    let home = Home::new(&format!("{VALID_HEAD}[imap\nhost = \"x\"\n"));
    let stderr = failure(&home);
    let at = format!("{}:2:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
}

#[test]
fn a_wrong_value_names_the_path_and_line() {
    let home = Home::new(&format!(
        "{VALID_HEAD}\n[imap]\nport = \"993\"\n\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:4:8:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
}

#[test]
fn an_unknown_field_names_the_path_and_line() {
    let home = Home::new(&format!(
        "{VALID_HEAD}colour = true\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:2:1:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("colour"), "{stderr}");
}

// A bad address used to load and sync, failing only at the first Send.
#[test]
fn an_address_smtp_refuses_names_the_path_and_line() {
    let home = Home::new("email = \"me at example.com\"\n[secrets]\nstore = \"file\"\n");
    let stderr = failure(&home);
    let at = format!("{}:1:9:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("not an email address"), "{stderr}");
}

// Addresses differing only in case are one Account, keyed alike everywhere.
#[test]
fn an_address_named_twice_in_another_case_names_the_path_and_line() {
    let home = Home::new(&format!(
        "{VALID_HEAD}[secrets]\nstore = \"file\"\n\n[[account]]\nemail = \"Me@Example.com\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:6:9:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("named twice"), "{stderr}");
}

#[test]
fn plaintext_is_refused_for_a_remote_host() {
    let home = Home::new(&format!(
        "{VALID_HEAD}[imap]\nhost = \"imap.gmail.com\"\ntls = false\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:4:7:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("loopback"), "{stderr}");
}

#[test]
fn plaintext_smtp_is_refused_for_a_remote_host() {
    let home = Home::new(&format!(
        "{VALID_HEAD}[smtp]\nhost = \"smtp.gmail.com\"\ntls = false\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:4:7:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("loopback"), "{stderr}");
}

// Left out, a host is the Provider's: plaintext to it is refused as well.
#[test]
fn plaintext_is_refused_for_the_providers_own_host() {
    let home = Home::new(&format!(
        "{VALID_HEAD}provider = \"icloud\"\n[smtp]\ntls = false\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:4:7:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("loopback"), "{stderr}");
}

#[test]
fn an_unknown_provider_names_the_known_ones() {
    let home = Home::new(&format!(
        "{VALID_HEAD}provider = \"yahoo\"\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    let at = format!("{}:2:12:", home.config_path().display());
    assert!(stderr.contains(&at), "{stderr}");
    assert!(stderr.contains("icloud"), "{stderr}");
}

#[test]
fn a_secret_other_users_can_read_is_refused() {
    let home = Home::new(&format!("{VALID_HEAD}[secrets]\nstore = \"file\"\n"));
    let secret = home.secret_path();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o644)).unwrap();
    let stderr = failure(&home);
    assert!(stderr.contains(&secret.display().to_string()), "{stderr}");
    assert!(stderr.contains("chmod 600"), "{stderr}");
}

#[test]
fn a_terminal_of_the_wrong_kind_says_what_it_takes() {
    let home = Home::new(&format!(
        "{VALID_HEAD}terminal = 5\n[secrets]\nstore = \"file\"\n"
    ));
    let stderr = failure(&home);
    assert!(
        stderr.contains("a terminal's name, or a table with its `command`"),
        "{stderr}"
    );
}

// A config Postal cannot read is not one it may start without.
#[test]
fn an_unreadable_config_names_the_path() {
    let home = Home::new(&format!("{VALID_HEAD}[secrets]\nstore = \"file\"\n"));
    fs::set_permissions(home.config_path(), fs::Permissions::from_mode(0o000)).unwrap();
    let stderr = failure(&home);
    assert!(
        stderr.contains(&home.config_path().display().to_string()),
        "{stderr}"
    );
    assert!(stderr.contains("Permission denied"), "{stderr}");
}
