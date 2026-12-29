use std::{
    env,
    error::Error,
    ffi::OsString,
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::account::release::{
    failure::Failure,
    manager::Manager,
    published::{self, ARCHIVE},
    refused,
    version::Version,
};

/// The Team whose Developer ID signs every Release (scripts/sign-macos.sh).
const TEAM_ID: &str = "98Q4XXFTRN";

#[derive(Clone)]
pub struct Binary {
    path: PathBuf,
    manager: Option<Manager>,
}

impl Binary {
    /// The binary running now, unless cargo's: replacing a build from source
    /// would hide the checkout's changes.
    pub fn running() -> Result<Self, Box<dyn Error>> {
        let path = env::current_exe()?.canonicalize()?;
        let dir = path.parent().ok_or("postal runs from no directory")?;
        if cargo_bin().is_some_and(|bin| bin == dir) {
            return Err(format!(
                "{} is cargo's; update it with `git pull && make install`",
                path.display()
            )
            .into());
        }

        let manager = Manager::of(&path);
        Ok(Self { path, manager })
    }

    pub const fn manager(&self) -> Option<Manager> {
        self.manager
    }

    /// Where it was when Postal started: on Linux, once replaced, the
    /// running process's own path names a deleted file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether Postal may put a file in its directory, as an install does.
    pub fn writable(&self) -> bool {
        let dir = self.path.parent().unwrap_or_else(|| Path::new("."));
        tempfile::tempfile_in(dir).is_ok()
    }

    /// Puts release `version` in place of the binary, once it is checked;
    /// one that fails its sha256 or its signature is refused for good.
    pub fn install(&self, version: Version) -> Result<(), Failure> {
        if refused::is_refused(version) {
            let path = refused::path().unwrap_or_default();
            return Err(Failure::Refused(format!(
                "release {version} failed its checks before; delete {} to try it again",
                path.display()
            )));
        }

        let installed = self.replace(version);
        if let Err(Failure::Refused(why)) = &installed {
            tracing::warn!("release {version} refused: {why}");
            refused::refuse(version);
        }

        installed
    }

    fn replace(&self, version: Version) -> Result<(), Failure> {
        let dir = self
            .path
            .parent()
            .ok_or_else(|| Failure::missed("postal runs from no directory"))?;
        let archive = published::archive(version)?;
        let scratch = Scratch::new(dir).map_err(Failure::Missed)?;
        let binary = scratch.unpack(&archive).map_err(Failure::missed)?;
        signed(&binary, version)?;
        answers(&binary, version).map_err(Failure::Missed)?;
        // A rename replaces the file a running postal still has open, rather than writing into it.
        fs::rename(&binary, &self.path).map_err(Failure::missed)
    }
}

/// On macOS, that `binary` is signed with the Developer ID of the Releases.
fn signed(binary: &Path, version: Version) -> Result<(), Failure> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }

    let requirement =
        format!("-R=anchor apple generic and certificate leaf[subject.OU] = \"{TEAM_ID}\"");
    let output = Command::new(codesign())
        .args(["--verify", "--strict", &requirement])
        .arg(binary)
        .output()
        .map_err(|error| Failure::Missed(format!("codesign did not run: {error}")))?;
    if output.status.success() {
        return Ok(());
    }

    let why = String::from_utf8_lossy(&output.stderr);
    Err(Failure::Refused(format!(
        "release {version} is not signed by Postal's developer: {}",
        why.trim()
    )))
}

/// Test seam: `POSTAL_CODESIGN` runs in place of codesign, which a script
/// the tests publish could never satisfy.
fn codesign() -> OsString {
    env::var_os("POSTAL_CODESIGN").unwrap_or_else(|| "/usr/bin/codesign".into())
}

/// Where `cargo install`, and so `make install`, puts a binary.
fn cargo_bin() -> Option<PathBuf> {
    let home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| Path::new(&home).join(".cargo")))?;
    home.join("bin").canonicalize().ok()
}

/// Checks that the new binary runs on this machine and is the release
/// expected, before it replaces the one that works.
fn answers(binary: &Path, version: Version) -> Result<(), String> {
    let expected = format!("postal {version}\n");
    let why = match Command::new(binary).arg("--version").output() {
        Ok(output) if output.status.success() && output.stdout == expected.as_bytes() => {
            return Ok(());
        }
        Ok(output) => format!(
            "{}, {}",
            output.status,
            String::from_utf8_lossy(&output.stdout).trim()
        ),
        Err(error) => error.to_string(),
    };

    Err(format!("the release {version} does not run here: {why}"))
}

/// A directory beside the binary, so the final rename stays on one
/// filesystem; removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(dir: &Path) -> Result<Self, String> {
        let path = dir.join(format!(".postal-update-{}", std::process::id()));
        fs::create_dir(&path)
            .map_err(|error| format!("cannot write to {}: {error}", dir.display()))?;
        Ok(Self(path))
    }

    fn unpack(&self, archive: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
        let mut tar = Command::new("tar")
            .args(["-xzf", "-", "-C"])
            .arg(&self.0)
            .stdin(Stdio::piped())
            .spawn()?;
        // Dropping stdin closes it, which ends the archive for tar.
        let fed = tar.stdin.take().map(|mut stdin| stdin.write_all(archive));
        let status = tar.wait()?;
        if !status.success() || !matches!(fed, Some(Ok(()))) {
            return Err(format!("tar could not unpack {ARCHIVE}.tar.gz: {status}").into());
        }

        let binary = self.0.join(ARCHIVE).join("postal");
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755))?;
        Ok(binary)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}
