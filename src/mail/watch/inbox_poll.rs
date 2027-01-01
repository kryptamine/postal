use std::time::Duration;

use crate::{domain::folder_name::FolderName, mail::poll::Poll};

/// How often `STATUS` asks after the Inbox while IDLE watches another
/// Folder (ADR 0025).
const EVERY: Duration = Duration::from_mins(2);

/// When the Inbox is next due a `STATUS`, while another Folder is shown.
pub struct InboxPoll(Poll);

impl InboxPoll {
    pub fn new() -> Self {
        let mut poll = Poll::set_by("POSTAL_INBOX_POLL", EVERY);
        poll.restart();
        Self(poll)
    }

    /// How long IDLE on `shown` may last, at most `idle`, before the Inbox
    /// is due; `None` when it is due now, starting the wait for the next
    /// time. Showing the Inbox starts it too: IDLE watches it then.
    pub fn wait(&mut self, shown: &FolderName, idle: Duration) -> Option<Duration> {
        if *shown == *FolderName::inbox() {
            self.0.restart();
            return Some(idle);
        }

        if self.0.due() {
            self.0.restart();
            return None;
        }

        Some(idle.min(self.0.left()))
    }
}
