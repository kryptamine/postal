use std::{sync::LazyLock, time::Duration};

use tokio::time::Instant;

/// How long the terminal stays unfocused before the user counts as away;
/// where it never reports focus, twice that without a key. Tests set
/// `POSTAL_AWAY` in seconds, a fraction too.
static AWAY: LazyLock<Duration> = LazyLock::new(|| {
    let set = std::env::var("POSTAL_AWAY").ok();
    let test = set.and_then(|secs| Duration::try_from_secs_f64(secs.parse().ok()?).ok());
    test.unwrap_or(Duration::from_secs(5 * 60))
});

/// A click this soon after the focus came is the one that brought it: which
/// of the two a terminal reports first differs.
const FOCUSING: Duration = Duration::from_millis(150);

/// Whether the user is at the terminal, as its focus and their keys say.
pub struct Away {
    /// `None` until the terminal reports focus.
    focused: Option<bool>,
    /// The last key or use of the mouse, or the last change of focus.
    since: Instant,
    /// When the terminal last reported it got the focus.
    gained: Option<Instant>,
}

impl Away {
    pub fn new(focused: Option<bool>) -> Self {
        Self {
            focused,
            since: Instant::now(),
            gained: None,
        }
    }

    pub const fn focused(&self) -> Option<bool> {
        self.focused
    }

    pub const fn key(&mut self, now: Instant) {
        self.since = now;
    }

    pub fn focus(&mut self, focused: bool, now: Instant) {
        self.gained = focused.then_some(now);
        self.focused = Some(focused);
        self.since = now;
    }

    /// Whether a click pressed at `press` was only to focus the terminal.
    pub fn focusing(&self, press: Instant) -> bool {
        self.focused == Some(false) || self.gained.is_some_and(|at| press < at + FOCUSING)
    }

    /// When the user counts as away; never while the terminal has focus.
    pub fn from(&self) -> Option<Instant> {
        match self.focused {
            Some(true) => None,
            Some(false) => Some(self.since + *AWAY),
            None => Some(self.since + *AWAY * 2),
        }
    }
}
