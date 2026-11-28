use std::time::{Duration, SystemTime};

use tokio::time::Instant;

use crate::mail::takeover::held;

const TICK: Duration = Duration::from_secs(1);

/// How far the wall clock may run ahead of the monotonic one in a tick.
const JUMP: Duration = Duration::from_secs(5);

/// Resolves once the machine wakes from sleep and no Send is under way:
/// cutting SMTP short after the server took a Message would send it again.
pub async fn woke() {
    jumped().await;
    while held::sending() {
        tokio::time::sleep(TICK).await;
    }
}

/// The monotonic clock stops while the machine sleeps and the wall clock
/// does not, so a wake shows as a jump. Tests set `POSTAL_WAKE` in seconds:
/// a wake comes that long after the wait starts.
async fn jumped() {
    if let Some(secs) = std::env::var("POSTAL_WAKE")
        .ok()
        .and_then(|secs| secs.parse().ok())
    {
        tokio::time::sleep(Duration::from_secs(secs)).await;
        return;
    }

    let (mut wall, mut monotonic) = (SystemTime::now(), Instant::now());
    loop {
        tokio::time::sleep(TICK).await;
        let (wall_now, monotonic_now) = (SystemTime::now(), Instant::now());
        let walked = wall_now.duration_since(wall).unwrap_or_default();
        if walked > monotonic_now - monotonic + JUMP {
            return;
        }

        (wall, monotonic) = (wall_now, monotonic_now);
    }
}
