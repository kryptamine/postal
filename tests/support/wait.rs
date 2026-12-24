use std::time::{Duration, Instant};

/// How long a test waits before it calls Postal stuck. Indexing 700 Messages
/// takes a loaded Intel runner over ten seconds.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// Polls `condition` until it holds, for at most `PATIENCE`.
#[track_caller]
pub fn wait_for(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "timed out at {}",
            std::panic::Location::caller()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
