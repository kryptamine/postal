use std::{ffi::OsStr, io};

use futures::{StreamExt, stream::FuturesUnordered};
use tokio::sync::oneshot;

use crate::{account::browser, ui::state::toast::Toast};

/// The desktop openers handed a target and not yet exited, each with the
/// Toast its exit brings.
#[derive(Default)]
pub struct Openers(FuturesUnordered<oneshot::Receiver<Option<Toast>>>);

impl Openers {
    /// Hands `target` to the opener; `exited` makes the Toast of how it went.
    pub fn open(
        &self,
        target: impl AsRef<OsStr>,
        exited: impl FnOnce(io::Result<()>) -> Option<Toast> + Send + 'static,
    ) -> io::Result<()> {
        let (send, exit) = oneshot::channel();
        browser::open(target, move |outcome| {
            // The TUI may have closed since.
            send.send(exited(outcome)).ok();
        })?;

        self.0.push(exit);
        Ok(())
    }

    /// The Toast of the next opener to exit that has one; pending while
    /// none runs.
    pub async fn exited(&mut self) -> Toast {
        loop {
            if self.0.is_empty() {
                return std::future::pending().await;
            }

            if let Some(Ok(Some(toast))) = self.0.next().await {
                return toast;
            }
        }
    }
}
