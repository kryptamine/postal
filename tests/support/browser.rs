use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};

use tempfile::TempDir;

use super::ahead::ahead;

/// The desktop's opener Postal runs, which a failure Toast names.
pub const OPENER: &str = if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

/// A directory ahead on `PATH` whose `open` and `xdg-open` write each URL
/// they are given to a file.
pub struct Browser {
    dir: TempDir,
}

impl Browser {
    pub fn new() -> Self {
        Self::exiting(0)
    }

    /// One whose opener records the target, then exits with `code`, as
    /// `xdg-open` does with no handler for it.
    pub fn exiting(code: u8) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$1\" >> '{}'\nexit {code}\n",
            dir.path().join("opened").display()
        );
        for name in ["open", "xdg-open"] {
            let path = dir.path().join(name);
            fs::write(&path, &script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }

        Self { dir }
    }

    pub fn path(&self) -> PathBuf {
        ahead(self.dir.path())
    }

    pub fn opened(&self) -> Vec<String> {
        fs::read_to_string(self.dir.path().join("opened"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    pub fn wait_any(&self) -> String {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(first) = self.opened().into_iter().next() {
                return first;
            }

            assert!(Instant::now() < deadline, "nothing opened");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits for `urls` to be every URL opened so far.
    pub fn wait_for(&self, urls: &[&str]) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while self.opened() != urls {
            assert!(Instant::now() < deadline, "opened {:?}", self.opened());
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Plays the browser after Google's consent screen: requests Postal's
/// `redirect_uri` with `query`, and returns the status line.
pub fn follow_redirect(redirect_uri: &str, query: &str) -> String {
    let response = landing(redirect_uri, query);
    response.lines().next().unwrap_or_default().to_owned()
}

/// As [`follow_redirect`], returning the whole response: the page lands too.
pub fn landing(redirect_uri: &str, query: &str) -> String {
    let host = redirect_uri.strip_prefix("http://").unwrap();
    let mut stream = TcpStream::connect(host).unwrap();
    write!(
        stream,
        "GET /?{query} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}
