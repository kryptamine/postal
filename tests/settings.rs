//! Settings, opened with `,`: each change reaches `config.toml` at once,
//! Icons redraw the screen, and unlinking an Account leaves no trace of it.

use crate::support;

use std::{fs, os::unix::fs::PermissionsExt};

use support::{
    escape,
    fake_body::FakeBody,
    fake_imap::{APP_PASSWORD, EMAIL, FakeImap, FakeMessage},
    fake_oauth::{self, FakeOAuth, REFRESH_TOKEN},
    home::Home,
    quit, wait_for,
};
use termlens::{Key, Terminal};

const OTHER: &str = "me@icloud.example";
/// The answered mark in the Nerd Font look; the plain look draws none.
const ANSWERED: &str = "\u{f045a}";

fn inbox() -> FakeImap {
    FakeImap::start(vec![
        FakeMessage::new("Ada", "Weekly notes", "2024-11-18T09:00:00Z")
            .body(FakeBody::plain("Notes"))
            .unread(),
    ])
}

fn postal(home: &Home, keychain_fails: bool) -> Terminal {
    let builder = home.terminal().size(100, 30);
    let builder = if keychain_fails {
        builder.env("POSTAL_KEYCHAIN_FAIL", "locked")
    } else {
        builder
    };

    builder.spawn(env!("CARGO_BIN_EXE_postal")).unwrap()
}

fn settings(t: &mut Terminal) {
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("Settings") && s.contains("Secrets"))
        .unwrap();
}

fn config(home: &Home) -> String {
    fs::read_to_string(home.config_path()).unwrap()
}

// A tab per Section, with a heading and what it sets, the keys and the
// buttons for Enter and Esc; `l` and `h` move between the tabs too.
#[test]
fn settings_shows_a_tab_per_section() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    let screen = t.snapshot_after(|s| s.contains("esc close")).unwrap();
    // Contacts is a tab only where macOS Contacts can be read.
    let name = if cfg!(target_os = "macos") {
        "accounts_tab"
    } else {
        "accounts_tab_linux"
    };
    insta::assert_snapshot!(name, screen);
    // The tab shown and the row selected take the terminal's own yellow,
    // ANSI 3, whatever its theme makes of it.
    let yellow = |row: u16, col: u16| {
        screen
            .cell(row, col)
            .is_some_and(|c| c.style().fg == termlens::Color::Indexed(3))
    };
    assert!(
        yellow(6, 11) && screen.cell(6, 11).unwrap().style().reverse,
        "{screen}"
    );
    assert!(
        yellow(12, 12) && screen.cell(12, 12).unwrap().style().reverse,
        "{screen}"
    );

    t.send(Key::Char('l')).unwrap();
    let icons = t
        .snapshot_after(|s| s.contains("Nerd Font glyphs or plain symbols"))
        .unwrap();
    // `d` unlinks only on the Accounts tab, so no other tab offers it.
    assert!(!icons.contains("unlink"), "{icons}");
    t.send(Key::Char('h')).unwrap();
    t.wait_until(|s| s.contains("the Accounts Postal signs in to"))
        .unwrap();
    quit(t);
}

// The arrows move between the tabs as `l` and `h` do, and `?` names them.
#[test]
fn the_arrows_switch_the_tab_and_the_help_lists_them() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    t.send(Key::Right).unwrap();
    t.wait_until(|s| s.contains("Nerd Font glyphs or plain symbols"))
        .unwrap();
    t.send(Key::Left).unwrap();
    t.wait_until(|s| s.contains("the Accounts Postal signs in to"))
        .unwrap();

    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains("→ / ←")).unwrap();
    escape(&mut t, |s| !s.contains("→ / ←"));
    quit(t);
}

// Icons change without leaving the screen, and stay changed next run.
#[test]
fn icons_change_and_redraw_at_once() {
    let server = inbox();
    server.deliver(FakeMessage::new("Cy", "Old plans", "2024-11-17T09:00:00Z").answered());
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    // The Icons tab opens on the value in effect.
    t.send(Key::Tab).unwrap();
    t.wait_until(|s| s.contains("auto ✓")).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("nerd ✓")).unwrap();
    assert!(
        config(&home).contains("icons = \"nerd\""),
        "{}",
        config(&home)
    );

    escape(&mut t, |s| s.contains(ANSWERED) && !s.contains("Secrets"));
    quit(t);
}

// The Name goes to `config.toml` and the TUI opens again with it.
#[test]
fn the_name_is_typed_in_place() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    for _ in 0..3 {
        t.send(Key::Tab).unwrap();
    }

    t.send(Key::Enter).unwrap();
    // `q` and `j` are the Name's while it is typed.
    t.send_str("Ada jq").unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| config(&home).contains("name = \"Ada jq\""));

    t.send(Key::Char('q')).unwrap();
    t.wait_until(|s| s.contains("Weekly notes") && !s.contains("Secrets"))
        .unwrap();
    quit(t);
}

// The Send tab shows the hold `config.toml` sets, and a typed one replaces it.
#[test]
fn the_send_delay_is_shown_and_typed() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    for _ in 0..4 {
        t.send(Key::Tab).unwrap();
    }

    t.wait_until(|s| s.contains("10 seconds")).unwrap();
    // Below the formats, the tab opens on the one in effect.
    t.send(Key::Down).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send_str("3").unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| config(&home).contains("send-delay = 3"));
    t.wait_until(|s| s.contains("3 seconds")).unwrap();
    quit(t);
}

// The format every Account shares goes to `config.toml`, and back to
// plain leaves the key out, as an untouched file has it.
#[test]
fn the_compose_format_is_chosen() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    for _ in 0..4 {
        t.send(Key::Tab).unwrap();
    }

    t.wait_until(|s| s.contains("plain ✓")).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("markdown ✓")).unwrap();
    assert!(config(&home).contains("compose-format = \"markdown\""));
    t.send(Key::Up).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("plain ✓")).unwrap();
    assert!(
        !config(&home).contains("compose-format"),
        "{}",
        config(&home)
    );
    quit(t);
}

// A choice is written as the next run reads it: the key and the value
// spelled as `config.toml` takes them, or the next start refuses the file.
#[test]
fn every_choice_is_read_back_next_run() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    // Icons, Notify, then Send past Name.
    for (tabs, chosen) in [(1, "nerd ✓"), (1, "always ✓"), (2, "markdown ✓")] {
        for _ in 0..tabs {
            t.send(Key::Tab).unwrap();
        }

        t.send(Key::Down).unwrap();
        t.send(Key::Enter).unwrap();
        t.wait_until(|s| s.contains(chosen)).unwrap();
    }

    if cfg!(target_os = "macos") {
        t.send(Key::Tab).unwrap();
        t.wait_until(|s| s.contains("Postal opens mailto: links"))
            .unwrap();
        t.send(Key::Down).unwrap();
        t.send(Key::Enter).unwrap();
        t.wait_until(|s| s.contains("ghostty ✓")).unwrap();
    }

    quit(t);

    let mut t = postal(&home, false);
    settings(&mut t);
    let mut chosen = vec!["nerd ✓", "always ✓", "markdown ✓"];
    if cfg!(target_os = "macos") {
        chosen.push("ghostty ✓");
    }

    for (tabs, chosen) in [1, 1, 2, 1].into_iter().zip(chosen) {
        for _ in 0..tabs {
            t.send(Key::Tab).unwrap();
        }

        t.wait_until(|s| s.contains(chosen)).unwrap();
    }

    quit(t);
}

// A change edits its own key: the user's comments stay where they were.
#[test]
fn a_change_keeps_the_comments() {
    let server = inbox();
    let home = Home::for_server(&server);
    let seed = format!("# hand-written\n{}", config(&home));
    fs::write(home.config_path(), &seed).unwrap();
    let mut t = postal(&home, false);
    settings(&mut t);
    t.send(Key::Tab).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| config(&home).contains("icons = \"nerd\""));
    assert!(
        config(&home).starts_with("# hand-written\n"),
        "{}",
        config(&home)
    );
    // Back to the default, the key goes and the file is as it was.
    t.send(Key::Up).unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| config(&home) == seed);
    quit(t);
}

// A config Postal cannot read is never written over with the change alone.
#[test]
fn a_change_to_an_unreadable_config_fails_and_keeps_it() {
    let server = inbox();
    let home = Home::for_server(&server);
    let before = config(&home);
    let mut t = postal(&home, false);
    settings(&mut t);
    fs::set_permissions(home.config_path(), fs::Permissions::from_mode(0o000)).unwrap();
    t.send(Key::Tab).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    // The error names the config, cut to the popup's width.
    t.wait_until(|s| s.contains("postal/con") && s.contains("auto ✓"))
        .unwrap();
    quit(t);
    fs::set_permissions(home.config_path(), fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(config(&home), before);
}

// A config gone since the start is written anew, holding the change.
#[test]
fn a_change_to_a_removed_config_writes_it_anew() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    fs::remove_file(home.config_path()).unwrap();
    t.send(Key::Tab).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| fs::read_to_string(home.config_path()).is_ok_and(|c| c == "icons = \"nerd\"\n"));
    quit(t);
}

// Dotfiles keep `config.toml` as a link, and a mode set by hand is the
// user's: a change replaced the link with a file readable by everyone.
#[test]
fn a_change_writes_through_a_link_and_keeps_the_mode() {
    let server = inbox();
    let home = Home::for_server(&server);
    let dotfiles = tempfile::tempdir().unwrap();
    let target = dotfiles.path().join("config.toml");
    fs::write(&target, config(&home)).unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
    fs::remove_file(home.config_path()).unwrap();
    std::os::unix::fs::symlink(&target, home.config_path()).unwrap();

    let mut t = postal(&home, false);
    settings(&mut t);
    t.send(Key::Tab).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    wait_for(|| {
        fs::read_to_string(&target)
            .unwrap()
            .contains("icons = \"nerd\"")
    });
    quit(t);

    assert!(home.config_path().is_symlink());
    let mode = fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let left: Vec<_> = fs::read_dir(dotfiles.path()).unwrap().collect();
    assert_eq!(left.len(), 1, "{left:?}");
}

// A store that refuses the secrets leaves every secret where it was.
#[test]
fn a_refused_store_switch_changes_nothing() {
    let server = inbox();
    let home = Home::for_server(&server);
    let before = config(&home);
    let mut t = postal(&home, true);
    settings(&mut t);
    // The Secrets tab is the last, one back from the first; the test
    // Home keeps its secrets in files, so the keychain is the switch.
    t.send(Key::BackTab).unwrap();
    t.send(Key::Char('k')).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("keychain unavailable"))
        .unwrap();
    assert_eq!(config(&home), before);
    assert!(home.secret_path().exists());
    quit(t);
    // Undoing the copy asks the keychain too, and its refusal is logged.
    let log = fs::read_to_string(home.log_path()).unwrap();
    let refused = format!("{EMAIL}: keychain unavailable");
    assert!(log.contains(&refused), "{log}");
}

// A link opens Postal in the terminal chosen, or in a program of the
// user's own, which wins over the choice until a terminal is chosen again.
#[cfg(target_os = "macos")]
#[test]
fn the_terminal_of_a_mailto_link_is_chosen_or_typed() {
    let server = inbox();
    let home = Home::for_server(&server);
    let before = config(&home);
    let mut t = postal(&home, false);
    settings(&mut t);
    for _ in 0..5 {
        t.send(Key::Char('l')).unwrap();
    }

    t.wait_until(|s| s.contains("Postal opens mailto: links") && s.contains("off"))
        .unwrap();
    // The tab opens on the terminal in effect, under the handler's row.
    t.send(Key::Char('k')).unwrap();
    t.wait_until(|s| s.contains("enter set up")).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("ghostty ✓")).unwrap();
    wait_for(|| config(&home).contains("terminal = \"ghostty\""));

    t.send_str("jjjj").unwrap();
    t.send(Key::Enter).unwrap();
    t.send_str("/usr/local/bin/my term").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("/usr/local/bin/my term") && !s.contains("ghostty ✓"))
        .unwrap();
    wait_for(|| config(&home).contains("terminal = { command = \"/usr/local/bin/my term\" }"));

    t.send_str("kkkkk").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("terminal ✓")).unwrap();
    wait_for(|| config(&home) == before);
    quit(t);
}

// Add account leaves for the Provider list, and back again on Esc.
#[test]
fn add_account_opens_the_onboarding() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("iCloud") && !s.contains("Weekly notes"))
        .unwrap();

    escape(&mut t, |s| s.contains("Weekly notes"));
    quit(t);
}

/// The first Account at a Gmail-like server, the second at an iCloud-like one.
fn two(first: &FakeImap, second: &FakeImap) -> Home {
    two_signed_in_at(first, second, fake_oauth::shared())
}

/// `two`, the first Account's tokens from `oauth`.
fn two_signed_in_at(first: &FakeImap, second: &FakeImap, oauth: &FakeOAuth) -> Home {
    second.as_icloud();
    let server = |port: u16| format!("host = \"127.0.0.1\"\nport = {port}\ntls = false\n");
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\n\n[imap]\n{}\n[secrets]\nstore = \"file\"\n{}\n\
         [[account]]\nemail = \"{OTHER}\"\nprovider = \"icloud\"\n\n[account.imap]\n{}",
        server(first.port),
        oauth.config(),
        server(second.port),
    ));
    let secret = home.secret_path_of(OTHER);
    fs::write(&secret, format!("{APP_PASSWORD}\n")).unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    home
}

/// Every address `postal correspondent list` answers.
fn correspondents(home: &Home) -> String {
    let output = home
        .command(env!("CARGO_BIN_EXE_postal"))
        .args(["correspondent", "list"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

// An unlinked Account leaves the config, its secret and the Cache, its
// Correspondents too, and the TUI opens again with the others.
#[test]
fn unlinking_an_account_forgets_it() {
    let first = inbox();
    let second = FakeImap::start(vec![FakeMessage {
        from_address: "bob@example.com",
        ..FakeMessage::new("Bob", "Bravo notes", "2024-11-17T09:00:00Z")
    }]);
    let home = two(&first, &second);
    let mut t = postal(&home, false);
    t.wait_until(|s| s.contains("Bravo notes")).unwrap();
    wait_for(|| correspondents(&home).contains("bob@example.com"));
    settings(&mut t);
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('d')).unwrap();
    t.wait_until(|s| s.contains(&format!("Unlink {OTHER}")))
        .unwrap();
    t.send(Key::Char('y')).unwrap();
    t.wait_until(|s| s.contains("Weekly notes") && !s.contains("Bravo notes"))
        .unwrap();
    wait_for(|| !home.secret_path_of(OTHER).exists());

    assert!(!config(&home).contains(OTHER), "{}", config(&home));
    assert!(config(&home).contains(EMAIL), "{}", config(&home));
    assert!(!home.secret_path_of(OTHER).exists());
    assert!(home.secret_path().exists());
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let left: i64 = cache
        .query_row(
            "SELECT count(*) FROM message WHERE account = ?1",
            [OTHER],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    assert!(!correspondents(&home).contains("bob@example.com"));
    quit(t);
}

// A secret left behind would sign the Account in again: an unlink that
// cannot delete it says so.
#[test]
fn an_unlink_that_cannot_delete_the_secret_fails() {
    let first = inbox();
    let second = FakeImap::start(vec![]);
    let home = two(&first, &second);
    let mut t = postal(&home, false);
    settings(&mut t);
    let secrets = home.secret_path_of(OTHER).parent().unwrap().to_owned();
    fs::set_permissions(&secrets, fs::Permissions::from_mode(0o500)).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('j')).unwrap();
    t.send(Key::Char('d')).unwrap();
    t.wait_until(|s| s.contains(&format!("Unlink {OTHER}")))
        .unwrap();
    t.send(Key::Char('y')).unwrap();
    let failed = format!("unlinking {OTHER}: ");
    wait_for(|| fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(&failed)));
    fs::set_permissions(&secrets, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(home.secret_path_of(OTHER).exists());
    quit(t);
}

/// Unlinks the first Account from Settings.
fn unlink_first(t: &mut Terminal) {
    settings(t);
    t.send(Key::Char('d')).unwrap();
    t.wait_until(|s| s.contains(&format!("Unlink {EMAIL}")))
        .unwrap();
    t.send(Key::Char('y')).unwrap();
}

// A copy of the refresh token left anywhere would still read the mail, so
// Google is asked to revoke it.
#[test]
fn unlinking_an_oauth_account_revokes_its_token() {
    let (first, second, oauth) = (inbox(), FakeImap::start(vec![]), FakeOAuth::start());
    let home = two_signed_in_at(&first, &second, &oauth);
    let mut t = postal(&home, false);
    unlink_first(&mut t);
    wait_for(|| oauth.revocations() == [REFRESH_TOKEN]);
    wait_for(|| !config(&home).contains(EMAIL));
    quit(t);
}

// Offline or refused, the revocation does not hold the unlink up: the
// local copy of the token goes anyway.
#[test]
fn an_unlink_forgets_the_account_when_the_revocation_fails() {
    let (first, second, oauth) = (inbox(), FakeImap::start(vec![]), FakeOAuth::start());
    let home = two_signed_in_at(&first, &second, &oauth);
    let mut t = postal(&home, false);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    oauth.down();
    unlink_first(&mut t);
    let failed = format!("revoking the token of {EMAIL} failed");
    wait_for(|| fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(&failed)));
    wait_for(|| !home.secret_path().exists());
    assert!(!config(&home).contains(EMAIL), "{}", config(&home));
    quit(t);
}

// Any key but `y` keeps the Account, Ctrl-Y too.
#[test]
fn any_key_but_y_keeps_the_account() {
    let first = inbox();
    let second = FakeImap::start(vec![]);
    let home = two(&first, &second);
    let before = config(&home);
    let mut t = postal(&home, false);
    settings(&mut t);
    t.send(Key::Char('d')).unwrap();
    t.wait_until(|s| s.contains(&format!("Unlink {EMAIL}")))
        .unwrap();
    t.send(Key::Ctrl('y')).unwrap();
    t.wait_until(|s| !s.contains("Unlink")).unwrap();
    t.send(Key::Char('d')).unwrap();
    t.wait_until(|s| s.contains(&format!("Unlink {EMAIL}")))
        .unwrap();
    t.send(Key::Char('n')).unwrap();
    t.wait_until(|s| !s.contains("Unlink")).unwrap();
    assert_eq!(config(&home), before);
    quit(t);
}

/// Settings in a box too narrow for every tab, tabbed over to Mailto.
fn narrow_on_mailto(home: &Home) -> Terminal {
    let mut t = home
        .terminal()
        .size(48, 22)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char(',')).unwrap();
    // The tabs past the box's width are off screen, Secrets among them.
    t.wait_until(|s| s.contains("Settings") && s.contains("Accounts"))
        .unwrap();
    for _ in 0..5 {
        t.send(Key::Tab).unwrap();
    }

    t.wait_until(|s| s.contains("Mailto") && s.contains("mailto: link"))
        .unwrap();
    t
}

// On a narrow terminal, tabbing to a rightmost section keeps its tab visible.
#[test]
fn narrow_settings_scrolls_tabs_to_the_chosen_one() {
    let server = inbox();
    let home = Home::for_server(&server);
    let t = narrow_on_mailto(&home);
    let tab_row = t.screen().row_text(2);
    assert!(tab_row.contains("Mailto"), "{tab_row}");
    quit(t);
}

// On a narrow terminal, a long value still leaves the row's label readable;
// only macOS lists the terminal a mailto: link opens in.
#[test]
#[cfg(target_os = "macos")]
fn narrow_settings_keeps_row_labels() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = narrow_on_mailto(&home);
    t.wait_until(|s| s.contains("own command")).unwrap();
    for _ in 0..7 {
        t.send(Key::Char('j')).unwrap();
    }

    t.send(Key::Enter).unwrap();
    t.send_str("/usr/local/bin/very-long-custom-terminal-launcher-wrapper-script")
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("own command") && s.contains("/usr/local/bin/"))
        .unwrap();
    quit(t);
}

/// The popup's rows, from its title to its bottom border.
fn popup_rows(screen: &termlens::Screen) -> String {
    let rows: Vec<_> = (0..screen.rows()).map(|r| screen.row_text(r)).collect();
    let top = rows.iter().position(|r| r.contains("┌ Settings")).unwrap();
    let col = rows[top].chars().position(|c| c == '┌').unwrap_or(0);
    let bottom = (top + 1..rows.len())
        .find(|&r| rows[r].chars().nth(col) == Some('└'))
        .unwrap();
    rows[top..=bottom].join("\n")
}

// What a narrow box keeps in view: the question below the list, tabs
// scrolled as far left as still shows the chosen one, values and details
// cut short of the border, and the selected row.
#[test]
#[cfg(target_os = "macos")]
fn narrow_settings_lays_out_each_tab() {
    let server = inbox();
    let home = Home::for_server(&server);
    // A home whose preferences name a postal: Postal is the mailto: handler.
    // `defaults` reads no preferences under `/var`; `/private/var` works.
    let user = tempfile::tempdir().unwrap();
    let user_home = user.path().canonicalize().unwrap();
    let preferences = user_home.join("Library/Preferences");
    fs::create_dir_all(&preferences).unwrap();
    fs::write(
        preferences.join("dev.postalmail.mailto.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
         <key>postal</key><string>/usr/local/bin/postal</string></dict></plist>\n",
    )
    .unwrap();
    let mut t = home
        .terminal()
        .size(43, 21)
        .env("HOME", &user_home)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("Settings") && s.contains("esc close"))
        .unwrap();
    let mut shots = Vec::new();
    let mut shot = |t: &mut Terminal, shown: &str| {
        let screen = t.snapshot_after(|s| s.contains(shown)).unwrap();
        shots.push(popup_rows(&screen));
    };

    t.send(Key::Char('d')).unwrap();
    shot(&mut t, "Unlink me");
    t.send(Key::Char('n')).unwrap();
    t.wait_until(|s| !s.contains("Unlink me")).unwrap();
    t.send(Key::Tab).unwrap();
    shot(&mut t, "Nerd Font glyphs or");
    for _ in 0..4 {
        t.send(Key::Tab).unwrap();
    }

    // The tab opens on the terminal in effect, under the handler's row.
    t.send(Key::Char('k')).unwrap();
    shot(&mut t, "remove");
    for _ in 0..9 {
        t.send(Key::Char('j')).unwrap();
    }

    shot(&mut t, "▸ own command");
    t.send(Key::Enter).unwrap();
    t.send_str("/usr/local/bin/a-terminal-launcher").unwrap();
    t.send(Key::Enter).unwrap();
    shot(&mut t, "own command /usr/local/bin/a");
    // `?` lists the keys of Settings over it.
    t.send(Key::Char('?')).unwrap();
    t.wait_until(|s| s.contains(" Help ") && s.contains("unlink account"))
        .unwrap();
    escape(&mut t, |s| !s.contains(" Help "));
    quit(t);
    insta::assert_snapshot!(shots.join("\n\n"));
}

// The keys change with what is asked: `Esc` closes Settings only while
// nothing is, and `Enter` is not named where it does nothing.
#[test]
fn settings_says_what_its_keys_do_as_it_stands() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = postal(&home, false);
    settings(&mut t);
    let rest = "↑↓ select · ? help · esc close";
    let mut says = |key: Key, keys: &str| {
        t.send(key).unwrap();
        t.wait_until(|s| s.contains(&format!("│ {keys}  ")))
            .unwrap();
    };

    says(Key::Char('d'), "y unlink · esc cancel");
    says(
        Key::Esc,
        &format!("tab section · L sign in · d unlink · {rest}"),
    );
    says(Key::Down, &format!("enter edit · tab section · {rest}"));
    // The value in effect is selected on a tab of values.
    says(Key::Tab, &format!("tab section · {rest}"));
    says(Key::Down, &format!("enter use this · tab section · {rest}"));
    for _ in 0..3 {
        t.send(Key::Tab).unwrap();
    }

    t.send_str("jjjj").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("│ enter save · esc cancel  "))
        .unwrap();
    t.send_str("x").unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("the delay is whole seconds"))
        .unwrap();
    // What to type takes the place of what was wrong before.
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("type whole seconds") && !s.contains("the delay is whole seconds"))
        .unwrap();
    escape(&mut t, |s| s.contains("esc close"));
    escape(&mut t, |s| !s.contains(" Settings "));
    quit(t);
}

// A box only just wide or tall enough draws its tabs; one row shorter it
// says the terminal is too small.
#[test]
fn settings_draws_down_to_its_least_size() {
    let server = inbox();
    let home = Home::for_server(&server);
    for (size, fits) in [((24, 30), true), ((80, 15), true), ((80, 14), false)] {
        let mut t = home
            .terminal()
            .size(size.0, size.1)
            .spawn(env!("CARGO_BIN_EXE_postal"))
            .unwrap();
        t.wait_until(|s| s.contains("Weekly notes")).unwrap();
        t.send(Key::Char(',')).unwrap();
        let screen = t
            .snapshot_after(|s| {
                s.contains("Settings") && (s.contains("esc") || s.contains("small"))
            })
            .unwrap();
        assert_eq!(screen.contains("Accounts"), fits, "{screen}");
        assert_eq!(screen.contains("terminal too small"), !fits, "{screen}");
        if size.0 == 24 {
            // The address gives way to its provider, cut with an ellipsis.
            insta::assert_snapshot!(popup_rows(&screen));
        }

        quit(t);
    }
}

// The blank columns between the tabs count too, or the last is cut short.
#[test]
fn narrow_settings_shows_the_chosen_tab_whole() {
    let server = inbox();
    let home = Home::for_server(&server);
    let mut t = home
        .terminal()
        .size(51, 22)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char(',')).unwrap();
    t.wait_until(|s| s.contains("Settings") && s.contains("Accounts"))
        .unwrap();
    for _ in 0..5 {
        t.send(Key::Tab).unwrap();
    }

    let screen = t.snapshot_after(|s| s.contains("mailto: link")).unwrap();
    assert!(screen.row_text(2).contains(" Mailto "), "{screen}");
    quit(t);
}
