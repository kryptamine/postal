use std::{
    env,
    error::Error,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use crate::{
    account::release::restarted::Restarted,
    account::unlink,
    account::xdg,
    app::beside::Linked,
    app::moved,
    app::on_screen::on_screen,
    app::onboard,
    app::session::{Opening, session},
    app::signed_in::opened,
    cache,
    compose::forwarded,
    compose::outbox::Outbox,
    mail::held,
    mail::sync_lock::{Kind, SyncLock},
    ui,
    ui::attachment_file,
    ui::exit::Exit,
    ui::move_here::move_here,
    ui::releases::Releases,
    ui::terminal_slot::TerminalSlot,
};

/// The TUI, left for the Onboarding on `L` or from Settings, and opened
/// again after it; after Settings, with the Accounts the config names now.
/// A `linked` one opens the link's Draft once it starts.
pub fn run(linked: Option<Linked>) -> Result<(), Box<dyn Error>> {
    let dir = xdg::config_dir()?;
    let (lock, mut link) = match linked {
        Some(Linked { lock, link }) => (Some(lock), Some(link)),
        None => (SyncLock::try_take(Kind::Tui)?, None),
    };

    let mut releases = Releases::new();
    let mut restarted = Restarted::take();
    let left = on_screen(async |slot| {
        let Some(lock) = taken(slot, &dir, lock).await? else {
            return Ok(Left::Quit);
        };

        hold(lock);
        let (mut configs, mut sign_ins) = opened(slot, &dir).await?;
        let mut failure = None;
        loop {
            let opening = Opening {
                failure,
                link: link.take(),
                restarted: restarted.take(),
                releases: &mut releases,
            };

            let session = session(slot, &dir, &configs, &sign_ins, opening);
            let exit = Box::pin(session).await?;
            // Let go with the program still open, the Cache is another's now.
            if !held::released() {
                cache::settle(&xdg::cache_dir()?);
            }

            failure = None;
            match exit {
                Exit::Quit => return Ok(Left::Quit),
                Exit::Moved => return Ok(Left::Moved),
                Exit::Restart(binary) => return Ok(Left::Restart(binary)),
                Exit::SignIn { account, refused } => {
                    if refused {
                        sign_ins[account] = None;
                    }

                    let (config, sign_in) = (&configs[account], &mut sign_ins[account]);
                    failure = onboard::sign_in_again(slot, &dir, config, sign_in).await?;

                    continue;
                }
                Exit::AddAccount => failure = onboard::add_account(slot, &dir).await?,
                Exit::Unlink(email) => {
                    if let Err(error) = unlink::unlink(&dir, &email).await {
                        tracing::error!("unlinking {email}: {error}");
                        failure = Some("unlink failed");
                    }
                }
                Exit::Reload => {}
            }

            (configs, sign_ins) = opened(slot, &dir).await?;
        }
    })?;

    match left {
        Left::Restart(binary) => Err(restart(&binary).into()),
        left => {
            farewell(matches!(left, Left::Moved));
            Ok(())
        }
    }
}

enum Left {
    Quit,
    Moved,
    /// To run the Release installed at this path.
    Restart(PathBuf),
}

/// Runs `binary` in place of this process, with its arguments but a
/// `mailto:` link, whose Draft was composed already. Returns only on failure.
fn restart(binary: &Path) -> std::io::Error {
    tracing::info!("restarting on {}", binary.display());
    ui::logging::flush();
    // Left to `exec`, the lock may outlive it, and the new process would ask
    // to move Postal here from its own terminal.
    held::release();
    let args = env::args_os().skip(1);
    let args = args.filter(|arg| !arg.to_string_lossy().starts_with("mailto:"));
    Command::new(binary).args(args).exec()
}

/// What the terminal is told once the screen is handed back: where the
/// TUI moved, or that a Send still held waits for a sync.
#[expect(
    clippy::print_stderr,
    reason = "the screen is handed back, so stderr reaches the user"
)]
fn farewell(moved: bool) {
    if moved {
        eprintln!("{}", moved::line());
    } else if Outbox::new(xdg::data_dir().ok(), Duration::ZERO)
        .next_hold()
        .is_some()
    {
        eprintln!("postal: a held Send stays in the Outbox and leaves on the next sync");
    }
}

/// The lock: `lock`, else whatever holds it gives it up, as the user says.
async fn taken(
    slot: &mut TerminalSlot,
    dir: &Path,
    lock: Option<SyncLock>,
) -> Result<Option<SyncLock>, Box<dyn Error>> {
    if lock.is_some() {
        return Ok(lock);
    }

    let (tty, background) = slot.take()?;
    let theme = onboard::onboarding_theme(dir, background)?;
    Ok(move_here(tty, &theme).await?)
}

/// Keeps `lock` for a TUI in another terminal to ask for, then clears what
/// the last session left.
fn hold(lock: SyncLock) {
    held::hold(lock);
    moved::listen();
    attachment_file::clear();
    if let Err(error) = forwarded::sweep() {
        tracing::warn!("removing the files of forwards gone failed: {error}");
    }
}
