use std::{fmt::Write, time::Duration};

use tokio::time::Instant;

use crate::{mail::connection::outage::Outage, render::stack_str::StackStr};

/// The connection state in the hint line's right slot; silent when live.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    Live,
    /// The first fetch or a Backfill: `done` of `total` Messages so far.
    Syncing {
        done: u32,
        total: u32,
    },
    /// A resync of a cached Folder under way, as ^r asks for.
    Updating,
    Connecting,
    /// What a Reply or Forward waits on, before the editor opens.
    Fetching,
    /// Down for `outage`, the next attempt at `retry`.
    Retrying {
        outage: Outage,
        retry: Instant,
    },
    /// The server takes the sign-in but keeps the mailbox closed, as Outlook
    /// does while IMAP is off. Reconnects go on, with no countdown shown.
    Closed,
    /// The server no longer accepts the Account; nothing is retried.
    SignedOut,
}

impl Status {
    /// The text at `now`, empty when live.
    pub fn text(self, now: Instant) -> StackStr<40> {
        let mut text = StackStr::new();
        // Every text fits, so the write cannot fail.
        (match self {
            Self::Live => Ok(()),
            Self::Syncing { done, total } => write!(text, "syncing {done}/{total}"),
            Self::Updating => text.write_str("updating…"),
            Self::Connecting => text.write_str("connecting…"),
            Self::Fetching => text.write_str("fetching the Message…"),
            Self::Retrying { outage, retry } => {
                let label = match outage {
                    Outage::Offline => "offline",
                    Outage::Busy => "server busy",
                    Outage::Failed => "error",
                };

                write!(text, "{label} · retry in {}s", seconds_left(retry, now))
            }
            Self::Closed => text.write_str("IMAP closed · L sign in"),
            Self::SignedOut => text.write_str("signed out · L sign in"),
        })
        .ok();

        text
    }

    /// How bad it is, for the worst of several Accounts to show.
    pub const fn rank(self) -> u8 {
        match self {
            Self::Live => 0,
            Self::Fetching => 1,
            Self::Updating => 2,
            Self::Syncing { .. } => 3,
            Self::Connecting => 4,
            Self::Retrying { .. } => 5,
            Self::Closed => 6,
            Self::SignedOut => 7,
        }
    }

    /// Whether only the user can bring the Account back, so `L` offers to
    /// sign it in again.
    pub const fn needs_sign_in(self) -> bool {
        matches!(self, Self::Closed | Self::SignedOut)
    }

    /// Whether the text warns, rather than tells of work under way.
    pub const fn warns(self) -> bool {
        matches!(self, Self::Retrying { .. } | Self::Closed)
    }

    /// When the countdown next ticks down; `None` while there is none.
    pub fn ticks_at(self, now: Instant) -> Option<Instant> {
        let Self::Retrying { retry, .. } = self else {
            return None;
        };

        let left = seconds_left(retry, now);
        (left > 0).then(|| retry - Duration::from_secs(left - 1))
    }
}

/// Whole seconds until `retry`, rounded up.
pub fn seconds_left(retry: Instant, now: Instant) -> u64 {
    whole_seconds(retry.saturating_duration_since(now))
}

/// `left` in whole seconds, rounded up.
pub fn whole_seconds(left: Duration) -> u64 {
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}
