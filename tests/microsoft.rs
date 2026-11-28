//! A Microsoft Account signs in through Microsoft's consent page as a public
//! client, which sends no secret, and keeps the refresh token Microsoft
//! rotates on every refresh.

use crate::support;

use std::fs;

use support::{
    browser::{Browser, follow_redirect},
    editor::SendingEditor,
    fake_imap::{EMAIL, FakeImap, FakeMessage, Outage, xoauth2},
    fake_oauth::{CODE, FakeOAuth, REFRESH_TOKEN, ROTATED_TOKEN},
    fake_smtp::FakeSmtp,
    home::Home,
    query::{self, Form},
    quit, wait_for,
};
use termlens::{Key, Terminal};

const MAIL_SCOPE: &str = "https://outlook.office.com/IMAP.AccessAsUser.All";
const GRANTED: &str = "https://outlook.office.com/IMAP.AccessAsUser.All \
                       https://outlook.office.com/SMTP.Send openid email";
const WRITTEN: &str = "To: Bob Example <bob@example.com>\nSubject: Plans\n\nHi Bob\n";

/// The fake servers, the file store and the fake OAuth server.
fn servers(imap: &FakeImap, smtp_port: u16, oauth: &FakeOAuth) -> String {
    format!(
        "[imap]\nhost = \"127.0.0.1\"\nport = {}\ntls = false\n\n\
         [smtp]\nhost = \"127.0.0.1\"\nport = {smtp_port}\ntls = false\n\n\
         [secrets]\nstore = \"file\"\n{}",
        imap.port,
        oauth.config()
    )
}

fn microsoft() -> FakeOAuth {
    let oauth = FakeOAuth::start();
    oauth.grant_scope(GRANTED);
    oauth
}

fn hello() -> FakeImap {
    FakeImap::start(vec![FakeMessage::new(
        "Ada Lovelace",
        "Weekly notes",
        "2024-11-18T09:00:00Z",
    )])
}

/// A config with no Account yet.
fn seeded(imap: &FakeImap, oauth: &FakeOAuth) -> Home {
    let home = Home::new(&servers(imap, 1, oauth));
    fs::remove_file(home.secret_path()).unwrap();
    home
}

/// A Microsoft Account signed in already, sending to `smtp_port`.
fn signed_in(imap: &FakeImap, smtp_port: u16, oauth: &FakeOAuth) -> Home {
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\nprovider = \"microsoft\"\n\n{}",
        servers(imap, smtp_port, oauth)
    ));
    fs::write(home.secret_path(), format!("{REFRESH_TOKEN}\n")).unwrap();
    home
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

/// Picks Microsoft, second on the Provider list, and returns the consent
/// page it opened.
fn choose_microsoft(t: &mut Terminal, browser: &Browser) -> Form {
    t.wait_until(|s| s.contains("Microsoft (Outlook, Microsoft 365)"))
        .unwrap();
    t.send(Key::Down).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.contains("Sign in to Microsoft in the browser."))
        .unwrap();
    query::of_url(&browser.wait_any())
}

/// Plays the user granting access: Microsoft redirects with the code.
fn grant(consent: &Form) {
    let granted = format!(
        "code={}&state={}",
        CODE.replace('/', "%2F"),
        consent["state"]
    );
    assert!(follow_redirect(&consent["redirect_uri"], &granted).contains("200"));
}

#[test]
fn a_consent_at_microsoft_writes_the_account_without_a_client_secret() {
    let (server, oauth) = (hello(), microsoft());
    let home = seeded(&server, &oauth);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    let consent = choose_microsoft(&mut t, &browser);
    assert_eq!(consent["client_id"], "4e0d827e-c4cb-4e4d-82ff-4e3a1ba5d8fd");
    assert!(
        consent["scope"].split(' ').any(|scope| scope == MAIL_SCOPE),
        "{consent:?}"
    );
    assert!(consent["scope"].contains("offline_access"), "{consent:?}");
    grant(&consent);

    t.wait_until(|s| s.contains(&format!("Signed in as {EMAIL}.")))
        .unwrap();
    assert!(t.wait_exit().unwrap().success());
    // A public client that sends a secret is refused by Microsoft.
    let requests = oauth.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(!requests[0].contains_key("client_secret"), "{requests:?}");
    assert_eq!(home.secret().as_deref(), Some(REFRESH_TOKEN));
    let config = fs::read_to_string(home.config_path()).unwrap();
    assert!(config.contains("provider = \"microsoft\"\n"), "{config}");
    assert!(
        server
            .commands()
            .iter()
            .any(|c| c == "AUTHENTICATE XOAUTH2"),
        "{:?}",
        server.commands()
    );

    // The written config must be one Postal starts from.
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    quit(t);
}

// A work account's ID token may name the address only as the sign-in name.
#[test]
fn an_id_token_without_email_signs_in_as_the_preferred_username() {
    let (server, oauth) = (hello(), microsoft());
    oauth.claims(&format!(r#"{{"preferred_username":"{EMAIL}"}}"#));
    let home = seeded(&server, &oauth);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    grant(&choose_microsoft(&mut t, &browser));

    t.wait_until(|s| s.contains(&format!("Signed in as {EMAIL}.")))
        .unwrap();
    assert!(t.wait_exit().unwrap().success());
}

// Microsoft hands back a new refresh token on every refresh; one never
// written would leave the next start on a token that runs out.
#[test]
fn a_rotated_refresh_token_is_written_for_the_next_start() {
    let (server, oauth) = (hello(), microsoft());
    oauth.rotate();
    let home = signed_in(&server, 1, &oauth);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    quit(t);

    assert_eq!(home.secret().as_deref(), Some(ROTATED_TOKEN));
    let requests = oauth.requests();
    let refresh = &requests[0];
    assert_eq!(refresh["grant_type"], "refresh_token");
    assert_eq!(refresh["refresh_token"], REFRESH_TOKEN);
    assert!(!refresh.contains_key("client_secret"), "{refresh:?}");
    assert!(
        refresh["scope"].split(' ').any(|scope| scope == MAIL_SCOPE),
        "{refresh:?}"
    );
}

#[test]
fn a_message_goes_out_over_xoauth2() {
    let (server, oauth, smtp) = (hello(), microsoft(), FakeSmtp::start());
    let home = signed_in(&server, smtp.port, &oauth);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &[]);
    t.wait_until(|s| s.contains("Weekly notes")).unwrap();
    t.send(Key::Char('c')).unwrap();

    wait_for(|| smtp.received().len() == 1);
    quit(t);
    assert_eq!(smtp.logins(), [("XOAUTH2".to_owned(), xoauth2())]);
}

// Outlook keeps IMAP closed on a new account; its own words name no fix.
#[test]
fn a_mailbox_with_imap_closed_says_where_to_open_it() {
    let (server, oauth) = (hello(), microsoft());
    server.fail(Outage::Unconnected);
    let home = seeded(&server, &oauth);
    let (browser, editor) = (Browser::new(), SendingEditor::new(WRITTEN));
    let mut t = spawn(&home, &browser, &editor, &["login"]);
    grant(&choose_microsoft(&mut t, &browser));

    t.wait_until(|s| s.contains("Sign-in failed") && s.contains("keeps IMAP closed"))
        .unwrap();
    assert_eq!(home.secret(), None);
}
