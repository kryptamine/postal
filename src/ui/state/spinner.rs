use std::{sync::LazyLock, time::Duration};

use tokio::time::Instant;

use crate::mail::status::Status;

// Eight-dot braille fills the whole cell, so it sits level with the text.
const FRAMES: [&str; 8] = ["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"];

const STEP: Duration = Duration::from_millis(100);

/// Every frame counts from here, so redraws between steps keep the glyph.
static ORIGIN: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Whether `status` is a sync under way, whose icon turns.
pub const fn turns(status: Status) -> bool {
    matches!(status, Status::Syncing { .. } | Status::Updating)
}

/// The glyph at `now`.
pub fn glyph(now: Instant) -> &'static str {
    FRAMES[usize::try_from(steps(now)).unwrap_or(0) % FRAMES.len()]
}

/// When the next glyph shows.
pub fn next(now: Instant) -> Instant {
    *ORIGIN + STEP * steps(now).saturating_add(1)
}

fn steps(now: Instant) -> u32 {
    let since = now.saturating_duration_since(*ORIGIN).as_millis() / STEP.as_millis();
    u32::try_from(since).unwrap_or(u32::MAX)
}
