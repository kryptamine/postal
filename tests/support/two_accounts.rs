use std::{fs, os::unix::fs::PermissionsExt};

use crate::support::{
    fake_imap::{APP_PASSWORD, EMAIL, FakeImap},
    fake_oauth,
    fake_smtp::FakeSmtp,
    home::Home,
};

/// The second Account, at iCloud.
pub const OTHER: &str = "me@icloud.example";

/// The first Account, `EMAIL`, at `imap[0]`, the second, `OTHER`, an iCloud
/// one with an app password at `imap[1]`, each sending through its `smtp`
/// and with its `top` lines, as a signature, in its table.
pub fn home(imap: [&FakeImap; 2], smtp: [&FakeSmtp; 2], top: [&str; 2]) -> Home {
    let server = |port: u16| format!("host = \"127.0.0.1\"\nport = {port}\ntls = false\n");
    let home = Home::new(&format!(
        "email = \"{EMAIL}\"\n{}\n[imap]\n{}\n[smtp]\n{}\n[secrets]\nstore = \"file\"\n{}\n\
         [[account]]\nemail = \"{OTHER}\"\nprovider = \"icloud\"\n{}\n\
         [account.imap]\n{}\n[account.smtp]\n{}",
        top[0],
        server(imap[0].port),
        server(smtp[0].port),
        fake_oauth::shared().config(),
        top[1],
        server(imap[1].port),
        server(smtp[1].port),
    ));
    let secret = home.secret_path_of(OTHER);
    fs::write(&secret, format!("{APP_PASSWORD}\n")).unwrap();
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o600)).unwrap();
    home
}
