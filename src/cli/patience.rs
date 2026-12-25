use std::time::Duration;

/// How long a command's work on one Account may take before it counts as
/// failed: no IMAP command times out on its own.
const PATIENCE: Duration = Duration::from_mins(5);

/// Tests set `POSTAL_SYNC_PATIENCE` in seconds, to wait less than `PATIENCE`.
pub fn patience() -> Duration {
    std::env::var("POSTAL_SYNC_PATIENCE")
        .ok()
        .and_then(|secs| secs.parse().ok())
        .map_or(PATIENCE, Duration::from_secs)
}

pub fn timed_out(patience: Duration) -> String {
    format!("timed out after {} s", patience.as_secs())
}
