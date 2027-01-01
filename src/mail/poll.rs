use std::time::{Duration, Instant};

/// What is due every so often, and at once until first `restart`ed.
pub struct Poll {
    last: Option<Instant>,
    every: Duration,
}

impl Poll {
    pub const fn new(every: Duration) -> Self {
        Self { last: None, every }
    }

    /// As `new`; tests set the variable `name` in seconds, as `every` is too
    /// slow to wait for.
    pub fn set_by(name: &str, every: Duration) -> Self {
        let set = std::env::var(name).ok().and_then(|secs| secs.parse().ok());
        Self::new(set.map_or(every, Duration::from_secs))
    }

    /// How long until it is due; zero once it is.
    pub fn left(&self) -> Duration {
        self.last.map_or(Duration::ZERO, |last| {
            self.every.saturating_sub(last.elapsed())
        })
    }

    pub fn due(&self) -> bool {
        self.left().is_zero()
    }

    pub fn restart(&mut self) {
        self.last = Some(Instant::now());
    }

    /// Makes it due at once.
    pub const fn expire(&mut self) {
        self.last = None;
    }
}
