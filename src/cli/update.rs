use std::error::Error;

use crate::{
    account::release::{self, install::Binary, version::Version},
    cli::command_output,
};

pub fn run() -> Result<(), Box<dyn Error>> {
    let binary = Binary::running()?;
    if let Some(manager) = binary.manager() {
        return Err(format!(
            "{} is {manager}'s; update it with `{}`",
            binary.path().display(),
            manager.upgrades().join("` or `")
        )
        .into());
    }

    let running = Version::running()?;
    let latest = release::latest()?;
    if latest <= running {
        command_output::print(&format!("postal {running} is the latest release\n"))?;
        return Ok(());
    }

    binary.install(latest)?;
    command_output::print(&format!("postal {running} updated to {latest}\n"))?;
    Ok(())
}
