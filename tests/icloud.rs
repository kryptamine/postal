//! An iCloud Account signs in with an app-specific password, checked by
//! `LOGIN` on the IMAP server before anything is written, and sends with it
//! over SMTP. The fake serves iCloud's capabilities and Folder names.

use crate::support;

use std::fs;

use support::{
    browser::Browser,
    editor::SendingEditor,
    fake_imap::{APP_PASSWORD, EMAIL, FakeImap, FakeMessage, LOGIN_USER},
    fake_smtp::FakeSmtp,
    home::Home,
    quit, wait_for,
};
use termlens::{Key, Terminal};

const WRITTEN: &str = "To: Bob Example <bob@example.com>\nSubject: Plans\n\nHi Bob\n";

/// The `[imap]` and `[smtp]` tables pointing at the fakes, and the file store.
fn servers(imap: &FakeImap, smtp_port: u16, smtp_tls: &str) -> String {
    format!(
        "[imap]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n\
         [smtp]\nhost = \"127.0.0.1\"\nport = {smtp_port}\n{smtp_tls}\n\
         [secrets]\nstore = \"file\"\n",
        imap.port
    )
}

/// A config with no Account yet.
fn seeded(imap: &FakeImap) -> Home {
    let home = Home::new(&servers(imap, 1, "tls = false\n"));
    fs::remove_file(home.secret_path()).unwrap();
    home
}

/// An iCloud Account signed in already, sending to `smtp_port`.
fn signed_in(imap: &FakeImap, smtp_port: u16, smtp_tls: &str) -> Home {
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\nprovider = \"icloud\"\n\n{}",
        servers(imap, smtp_port, smtp_tls)
    ));
    fs::write(home.secret_path(), format!("{APP_PASSWORD}\n")).unwrap();
    home
}

/// An iCloud-like server holding one Message in the Inbox.
fn icloud() -> FakeImap {
    let server = FakeImap::start(vec![FakeMessage::new(
        "Ada Lovelace",
        "Weekly notes",
        "2024-11-18T09:00:00Z",
    )]);
    server.as_icloud();
    server
}

fn spawn(home: &Home, browser: &Browser, editor: &SendingEditor, args: &[&str]) -> Terminal {
    home.terminal()
        .size(100, 30)
        .env("PATH", browser.path())
        .env("EDITOR", editor.command())
        .args(args)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

/// Picks iCloud, third on the Provider list.
fn choose_icloud(t: &mut Terminal) {
    t.wait_until(|s| s.contains("Google (Gmail)") && s.contains("iCloud"))
        .unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
}

/// Types `password` into the masked field and signs in with it.
fn type_password(t: &mut Terminal, password: &str) {
    t.wait_until(|s| s.contains("App-specific password:"))
        .unwrap();
    t.send_str(password).unwrap();
    let dots = "•".repeat(password.chars().count());
    let screen = t.snapshot_after(|s| s.contains(&dots)).unwrap();
    assert!(!screen.contains(password), "{screen:?}");
    t.send(Key::Enter).unwrap();
}

/// The `LOGIN` commands the server got, by user name.
fn logins(server: &FakeImap) -> Vec<String> {
    server
        .commands()
        .iter()
        .filter_map(|c| c.strip_prefix("LOGIN "))
        .map(|rest| rest.split(' ').next().unwrap().trim_matches('"').to_owned())
        .collect()
}

#[test]
fn an_app_specific_password_signs_in_and_is_written() {
    let server = icloud();
    let home = seeded(&server);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    choose_icloud(&mut t);
    // `q` and `j` type into a field rather than quit or move.
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str("qj").unwrap();
    t.wait_until(|s| s.contains("qj")).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send(Key::Backspace).unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains(&format!("Sign in to iCloud as {EMAIL}")))
        .unwrap();
    type_password(&mut t, APP_PASSWORD);

    t.wait_until(|s| s.contains(&format!("Signed in as {EMAIL}.")))
        .unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert_eq!(browser.opened(), Vec::<String>::new());
    assert_eq!(home.secret().as_deref(), Some(APP_PASSWORD));
    let config = fs::read_to_string(home.config_path()).unwrap();
    assert!(config.contains("provider = \"icloud\"\n"), "{config}");
    assert_eq!(logins(&server), [LOGIN_USER]);
    let commands = server.commands();
    assert!(
        !commands.iter().any(|c| c.starts_with("AUTHENTICATE")),
        "{commands:?}"
    );

    // The written config must be one Postal starts from, signing in the same way.
    server.clear_commands();
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    quit(t);
    assert!(logins(&server).iter().all(|user| user == LOGIN_USER));
}

// The address and its Provider lead the file, ahead of keys written before.
#[test]
fn a_login_writes_the_address_and_the_provider_first() {
    let server = icloud();
    let home = seeded(&server);
    let seed = fs::read_to_string(home.config_path()).unwrap();
    fs::write(home.config_path(), format!("name = \"Zoë\"\n{seed}")).unwrap();
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    choose_icloud(&mut t);
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    type_password(&mut t, APP_PASSWORD);
    t.wait_until(|s| s.contains(&format!("Signed in as {EMAIL}.")))
        .unwrap();
    assert!(t.wait_exit().unwrap().success());

    let config = fs::read_to_string(home.config_path()).unwrap();
    let head = format!("email = \"{EMAIL}\"\nprovider = \"icloud\"\nname = \"Zoë\"\n");
    assert!(config.starts_with(&head), "{config}");
}

// iCloud wants the whole address for a custom domain.
#[test]
fn the_whole_address_signs_in_where_the_name_part_is_refused() {
    let server = icloud();
    server.login_as(EMAIL);
    let home = seeded(&server);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    choose_icloud(&mut t);
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    type_password(&mut t, APP_PASSWORD);

    t.wait_until(|s| s.contains(&format!("Signed in as {EMAIL}.")))
        .unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert_eq!(logins(&server), [LOGIN_USER, EMAIL]);
}

#[test]
fn a_refused_password_writes_nothing_and_keeps_the_address_for_the_next_try() {
    let server = icloud();
    let home = seeded(&server);
    let seed = fs::read_to_string(home.config_path()).unwrap();
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    choose_icloud(&mut t);
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    type_password(&mut t, "wrong-password");

    t.wait_until(|s| {
        s.contains("Sign-in failed")
            && s.contains("refused the address or the app-specific password")
    })
    .unwrap();
    assert_eq!(home.secret(), None);
    assert_eq!(fs::read_to_string(home.config_path()).unwrap(), seed);

    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("App-specific password:") && s.contains(&"•".repeat(14)))
        .unwrap();
    t.send(Key::Esc).unwrap();
    t.wait_until(|s| s.contains("Your iCloud address:") && s.contains(EMAIL))
        .unwrap();
    t.send(Key::Enter).unwrap();
    type_password(&mut t, APP_PASSWORD);
    t.wait_until(|s| s.contains(&format!("Signed in as {EMAIL}.")))
        .unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert_eq!(home.secret().as_deref(), Some(APP_PASSWORD));
}

#[test]
fn a_lost_secret_asks_for_the_password_of_the_account_alone() {
    let server = icloud();
    let home = signed_in(&server, 1, "tls = false\n");
    fs::remove_file(home.secret_path()).unwrap();
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains(&format!("Sign in to iCloud as {EMAIL}")))
        .unwrap();
    type_password(&mut t, APP_PASSWORD);

    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    quit(t);
    assert_eq!(home.secret().as_deref(), Some(APP_PASSWORD));
    assert!(
        server
            .commands()
            .iter()
            .all(|c| !c.starts_with("AUTHENTICATE"))
    );
}

#[test]
fn a_password_never_reaches_the_log() {
    let server = icloud();
    let home = seeded(&server);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login", "-vv"]);
    choose_icloud(&mut t);
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    type_password(&mut t, APP_PASSWORD);
    t.wait_until(|s| s.contains("Signed in")).unwrap();
    assert!(t.wait_exit().unwrap().success());
    let mut t = spawn(&home, &browser, &editor, &["-vv"]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    quit(t);

    let login = home.log_path().with_extension("log.1");
    let log = fs::read_to_string(&login).unwrap() + &fs::read_to_string(home.log_path()).unwrap();
    assert!(log.contains(" C: "), "no wire trace: {log}");
    assert!(!log.contains(APP_PASSWORD), "logged the password: {log}");
}

#[test]
fn a_message_goes_out_with_the_password_and_is_saved_to_sent_messages() {
    let (server, smtp) = (icloud(), FakeSmtp::start());
    let home = signed_in(&server, smtp.port, "tls = false\n");
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char('c')).unwrap();

    wait_for(|| !server.appended().is_empty());
    quit(t);
    let logins = smtp.logins();
    let plain = format!("\0{EMAIL}\0{APP_PASSWORD}");
    assert_eq!(logins, [("PLAIN".to_owned(), plain)]);
    assert_eq!(smtp.received().len(), 1);
    let appended = server.appended();
    assert_eq!(appended.len(), 1);
    assert_eq!(appended[0].0, "Sent Messages");
}

// iCloud's SMTP takes no implicit TLS, and the password must never go out
// before the connection is encrypted.
#[test]
fn smtp_asks_for_starttls_before_it_signs_in() {
    let (server, smtp) = (icloud(), FakeSmtp::start());
    let home = signed_in(&server, smtp.port, "tls = true\nstarttls = true\n");
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char('c')).unwrap();

    wait_for(|| smtp.starttls() > 0);
    quit(t);
    assert!(smtp.logins().is_empty(), "{:?}", smtp.logins());
    assert!(smtp.received().is_empty());
}

// iCloud lists no SPECIAL-USE: its Trash is known by the name it gives it.
#[test]
fn a_delete_moves_to_deleted_messages_without_move() {
    let server = icloud();
    let home = signed_in(&server, 1, "tls = false\n");
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c == "IDLE"));
    t.send(Key::Backspace).unwrap();

    wait_for(|| server.subjects("Deleted Messages") == ["Weekly notes"]);
    quit(t);
    let uid = support::fake_imap::FIRST_UID;
    let commands = server.commands();
    assert!(
        commands.contains(&format!("UID COPY {uid} \"Deleted Messages\"")),
        "{commands:#?}"
    );
}

// A server without IDLE is asked by NOOP, which wakes for the screen.
#[test]
fn without_idle_a_noop_takes_in_new_mail() {
    let server = icloud();
    server.without_idle();
    let home = signed_in(&server, 1, "tls = false\n");
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    server.deliver(FakeMessage::new("Bob", "Lunch", "2024-11-19T09:00:00Z"));
    // Marking unread asks the sync connection, which ends its wait.
    t.send(Key::Char('U')).unwrap();

    t.wait_until(|s| s.contains("Lunch")).unwrap();
    quit(t);
    let commands = server.commands();
    assert!(commands.iter().any(|c| c == "NOOP"), "{commands:#?}");
    assert!(!commands.iter().any(|c| c == "IDLE"), "{commands:#?}");
}

// Enter on an empty password says why it stays, under the help that wraps
// to the box.
#[test]
fn an_empty_password_is_refused_with_a_reason() {
    let server = icloud();
    let home = seeded(&server);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = home
        .terminal()
        .size(60, 30)
        .env("PATH", browser.path())
        .env("EDITOR", editor.command())
        .args(["login"])
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    choose_icloud(&mut t);
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("App-specific password:"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("type the password"))
        .unwrap();
    insta::assert_snapshot!(screen);
    t.send(Key::Ctrl('c')).unwrap();
    t.wait_exit().unwrap();
    assert_eq!(logins(&server), Vec::<String>::new());
}

// In a short terminal the help is cut at the box's last row, which stays
// blank inside the border.
#[test]
fn the_password_help_is_cut_inside_a_short_box() {
    let server = icloud();
    let home = seeded(&server);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = home
        .terminal()
        .size(60, 7)
        .env("PATH", browser.path())
        .env("EDITOR", editor.command())
        .args(["login"])
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    // Too short to show iCloud, third on the list.
    t.wait_until(|s| s.contains("Google (Gmail)")).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Your iCloud address:"))
        .unwrap();
    t.send_str(EMAIL).unwrap();
    t.send(Key::Enter).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("iCloud takes an app-specific"))
        .unwrap();
    assert_eq!(
        screen.row_text(5),
        format!("│{}│", " ".repeat(58)),
        "{screen}"
    );
    t.send(Key::Ctrl('c')).unwrap();
    t.wait_exit().unwrap();
}
