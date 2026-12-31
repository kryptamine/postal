use std::{
    error::Error,
    thread::{self, JoinHandle},
    time::Duration,
};

use tokio::time::Instant;

use crate::{
    account::config::UpdateChoice,
    account::release::{
        self, failure::Failure, install::Binary, manager::Manager, refused, restarted::Restarted,
        version::Version,
    },
    ui::state::toast::Toast,
};

/// How often work under way is looked at.
const POLL: Duration = Duration::from_millis(200);
const EVERY: Duration = Duration::from_hours(24);

enum Work {
    /// A newer Release than the running one, not refused, if any.
    Check(JoinHandle<Option<Version>>),
    Install(Version, JoinHandle<Result<(), Failure>>),
}

/// The newer Release the TUI finds, installs as `update` asks, and restarts
/// on (ADR 0043).
pub struct Releases {
    /// `None` where the user could act on no Release: cargo's, or read-only
    /// with no package manager to upgrade it.
    binary: Option<Binary>,
    running: Option<Version>,
    choice: UpdateChoice,
    found: Option<Version>,
    installed: Option<Version>,
    /// `I` asked to restart once the Release is in place.
    asked: bool,
    work: Option<Work>,
    next_check: Instant,
    /// What came of the work, until a held Send's countdown lets it show.
    toast: Option<Toast>,
}

impl Releases {
    /// Checks nothing until `update` is chosen.
    pub fn new() -> Self {
        let binary = Binary::running()
            .ok()
            .filter(|binary| binary.manager().is_some() || binary.writable());
        Self {
            binary,
            running: Version::running().ok(),
            choice: UpdateChoice::Off,
            found: None,
            installed: None,
            asked: false,
            work: None,
            next_check: Instant::now(),
            toast: None,
        }
    }

    /// When work under way or the next check is due.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        if self.work.is_some() {
            return Some(now + POLL);
        }

        self.checks().then_some(self.next_check)
    }

    fn manager(&self) -> Option<Manager> {
        self.binary.as_ref().and_then(Binary::manager)
    }

    fn checks(&self) -> bool {
        let able = self.binary.is_some() && self.running.is_some();
        able && self.choice != UpdateChoice::Off && self.installed.is_none()
    }

    /// Takes the work that ended, or starts a check that is due; what came
    /// of it waits in `toast`.
    pub fn tick(&mut self, now: Instant) {
        if let Some(toast) = self.ticked(now) {
            self.toast = Some(toast);
        }
    }

    /// The Toast of the work that ended, once.
    pub const fn toast(&mut self) -> Option<Toast> {
        self.toast.take()
    }

    fn ticked(&mut self, now: Instant) -> Option<Toast> {
        match self.work.take() {
            Some(Work::Check(check)) if check.is_finished() => {
                let found = check.join().ok().flatten()?;
                self.found = Some(found);
                if let Some(manager) = self.manager() {
                    let upgrade = manager.upgrade();
                    return (self.choice != UpdateChoice::Off)
                        .then(|| Toast::until_key(format!("{found} out · {upgrade}")));
                }

                match self.choice {
                    UpdateChoice::Notify => {
                        Some(Toast::offering(format!("{found} out · I install")))
                    }
                    UpdateChoice::Install => self.install(found),
                    UpdateChoice::Off => None,
                }
            }
            Some(Work::Install(version, install)) if install.is_finished() => {
                let installed = install
                    .join()
                    .unwrap_or_else(|_| Err(Failure::missed("panicked")));
                self.installed(version, installed)
            }
            work @ Some(_) => {
                self.work = work;
                None
            }
            None => {
                if self.due(now).is_some_and(|due| due <= now) {
                    self.next_check = now + EVERY;
                    self.check();
                }

                None
            }
        }
    }

    fn check(&mut self) {
        let Some(running) = self.running else {
            return;
        };

        let managed = self.manager().is_some();
        self.work = Some(Work::Check(thread::spawn(move || {
            newer(running, managed).unwrap_or_else(|error| {
                tracing::info!("no Release found: {error}");
                None
            })
        })));
    }

    fn install(&mut self, version: Version) -> Option<Toast> {
        let binary = self.binary.clone().filter(|b| b.manager().is_none())?;
        let install = thread::spawn(move || binary.install(version));
        self.work = Some(Work::Install(version, install));
        self.asked
            .then(|| Toast::lasting(format!("installing {version}…")))
    }

    fn installed(&mut self, version: Version, installed: Result<(), Failure>) -> Option<Toast> {
        match installed {
            Ok(()) => {
                tracing::info!("Release {version} installed");
                self.installed = Some(version);
                Some(Toast::offering(format!("{version} installed · I restart")))
            }
            Err(Failure::Refused(why)) => {
                self.asked = false;
                self.found = None;
                tracing::warn!("Release {version} refused: {why}");
                Some(Toast::error(format!(
                    "{version} refused: it failed its checks"
                )))
            }
            Err(Failure::Missed(why)) => {
                tracing::warn!("Release {version} not installed: {why}");
                // Only `I` waits on it; else the next check tries again.
                std::mem::take(&mut self.asked)
                    .then(|| Toast::error(format!("{version} not installed")))
            }
        }
    }

    /// `I` on a Toast that offers it: installs the Release found, then
    /// restarts on it.
    pub fn act(&mut self) -> Option<Toast> {
        self.asked = true;
        let installing = matches!(self.work, Some(Work::Install(..)));
        match self.found {
            Some(found) if self.installed.is_none() && !installing => self.install(found),
            _ => None,
        }
    }

    /// `update` as chosen: on `install`, a Release found is installed now.
    pub fn choose(&mut self, choice: UpdateChoice) {
        self.choice = choice;
        let idle = self.work.is_none() && self.installed.is_none();
        if let (UpdateChoice::Install, Some(found), true) = (choice, self.found, idle) {
            self.install(found);
        }
    }

    /// Whether an installed Release waits for the restart.
    pub const fn waits(&self) -> bool {
        self.installed.is_some()
    }

    /// The binary to restart as, once a Release is in place and every
    /// countdown over: at once when `I` asked, else once the user is away
    /// and the screen `idle`. Leaves the new process what it needs to know.
    pub fn restart(&self, counted: bool, idle: bool, focused: Option<bool>) -> Option<&Binary> {
        let version = self.installed?;
        if !counted || !(self.asked || idle) {
            return None;
        }

        Restarted {
            version: version.to_string(),
            focused,
        }
        .write();
        self.binary.as_ref()
    }

    /// The Release tab's heading: the running version, and the one found.
    pub fn heading(&self) -> String {
        let mut running = self
            .running
            .map_or_else(|| "?".to_owned(), |v| v.to_string());
        if let Some(manager) = self.manager() {
            running = format!("{running} from {manager}");
        }

        match (self.installed, self.found) {
            (Some(installed), _) => format!("Release {running} · {installed} installed"),
            (None, Some(found)) => format!("Release {running} · {found} out"),
            (None, None) => format!("Release {running}"),
        }
    }
}

/// The latest Release, if it is news; to a `managed` binary it is none until
/// the package manager can be expected to have it.
fn newer(running: Version, managed: bool) -> Result<Option<Version>, Box<dyn Error>> {
    let latest = release::latest()?;
    let news =
        latest > running && !refused::is_refused(latest) && (!managed || release::settled(latest)?);
    Ok(news.then_some(latest))
}
