use std::{borrow::Cow, fmt::Write, time::Duration};

use tokio::time::Instant;

use crate::{mail::status::seconds_left, render::stack_str::StackStr};

const SHOWN_FOR: Duration = Duration::from_secs(3);
/// How long a lasting Toast stays if nothing replaces it.
const LASTING: Duration = Duration::from_secs(600);
/// Longer than any session runs, for a Toast that goes at a key.
const KEPT: Duration = Duration::from_secs(400 * 24 * 3600);

/// A short notice in the hint line's right slot. There is no queue: a new
/// Toast replaces the one shown.
pub struct Toast {
    pub text: Text,
    pub until: Instant,
    /// Drawn in the error colour rather than the default foreground.
    pub error: bool,
    /// `I` acts on a Release only while this shows.
    pub offers_release: bool,
    /// Goes at the first key, however long that takes.
    pub until_key: bool,
}

pub enum Text {
    Said(Cow<'static, str>),
    /// A Send held until the Toast goes, counted down while `u` takes it back.
    Held,
}

impl Toast {
    pub fn new(text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            text: Text::Said(text.into()),
            until: Instant::now() + SHOWN_FOR,
            error: false,
            offers_release: false,
            until_key: false,
        }
    }

    /// Shown until another replaces it, as while something is on its way.
    pub fn lasting(text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            until: Instant::now() + LASTING,
            ..Self::new(text)
        }
    }

    /// What `I` does with a Release, offered until another Toast replaces it.
    pub fn offering(text: String) -> Self {
        Self {
            until: Instant::now() + KEPT,
            offers_release: true,
            ..Self::new(text)
        }
    }

    pub fn until_key(text: String) -> Self {
        Self {
            until: Instant::now() + KEPT,
            until_key: true,
            ..Self::new(text)
        }
    }

    pub fn error(text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            error: true,
            ..Self::new(text)
        }
    }

    /// A Send held until `until`.
    pub const fn held(until: Instant) -> Self {
        Self {
            text: Text::Held,
            until,
            error: false,
            offers_release: false,
            until_key: false,
        }
    }

    /// The countdown of a held Send, as of `now`.
    pub fn countdown(&self, now: Instant) -> StackStr<48> {
        let left = seconds_left(self.until, now);
        let mut text = StackStr::new();
        // Any u64 fits, so the write cannot fail.
        write!(text, "sent in {left}s · u to undo").ok();
        text
    }

    pub const fn is_held(&self) -> bool {
        matches!(self.text, Text::Held)
    }

    /// When a countdown next shows a second less.
    pub fn ticks_at(&self, now: Instant) -> Option<Instant> {
        let left = seconds_left(self.until, now);
        (self.is_held() && left > 1).then(|| self.until - Duration::from_secs(left - 1))
    }
}
