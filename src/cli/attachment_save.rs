use std::{
    error::Error,
    path::{self, PathBuf},
};

use serde::Serialize;

use crate::{
    account::config::Config,
    account::named_file,
    account::sign_in::SignIn,
    account::xdg,
    cache::{OnServer, Reader},
    cli::answer::{Answer, Answers},
    cli::args::AttachmentSave,
    cli::ids,
    cli::patience::patience,
    domain::address::Address,
    mail::lone_attachment,
};

/// What a file saved may be read by: the umask decides.
const MODE: u32 = 0o666;

/// The file of `--json`, whose fields only grow (ADR 0017).
#[derive(Serialize)]
struct Row<'a> {
    message: &'a str,
    number: usize,
    name: &'a str,
    /// In octets, as written.
    size: usize,
    /// Absolute; a taken name gets a number.
    path: PathBuf,
}

/// `postal attachment save`: one attachment fetched on a connection of its
/// own, beside a TUI or not, and written to a file (ADR 0047).
impl Answers for AttachmentSave {
    fn answer(&self) -> Result<Answer, Box<dyn Error>> {
        let configs = Config::load(&xdg::config_dir()?.join("config.toml"))?;
        let emails: Vec<_> = configs.iter().map(|c| c.email.clone()).collect();
        let (account, key) = ids::parse_message(&self.id, &emails)?;
        let held = Reader::open(&xdg::cache_dir()?)?
            .on_server(account, key)?
            .ok_or_else(|| format!("no Folder in the Cache holds {}", self.id))?;
        let (index, attachment) = (held.attachments.iter().enumerate())
            .find(|(index, _)| index + 1 == self.number)
            .ok_or_else(|| format!("{} has no attachment {}", self.id, self.number))?;
        let dir = match &self.dir {
            Some(dir) => path::absolute(dir)?,
            None => xdg::download_dir()?,
        };

        let config = (configs.iter())
            .find(|config| config.email.is(account))
            .ok_or_else(|| format!("no Account {account} is set up"))?;
        let bytes = fetch(config, &held, index)?;
        let path = named_file::write_new(&dir, attachment.name, &bytes, MODE)?;
        let text = format!("{}\n", path.display());
        let row = Row {
            message: &self.id,
            number: self.number,
            name: attachment.name,
            size: bytes.len(),
            path,
        };

        Ok(Answer::new(&[row], text)?)
    }
}

fn fetch(config: &Config, held: &OnServer, index: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let signed_out = |email: &Address| format!("{email}: signed out; open Postal to sign in");
    let sign_in =
        SignIn::stored(config, &xdg::config_dir()?)?.ok_or_else(|| signed_out(&config.email))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let patience = patience();
    let fetched = runtime.block_on(async {
        let fetching = lone_attachment::fetch(config, &sign_in, held, index);
        tokio::time::timeout(patience, fetching).await
    });

    match fetched {
        Ok(Ok(bytes)) => Ok(bytes?),
        Ok(Err(error)) if error.signed_out() => Err(signed_out(&config.email).into()),
        Ok(Err(error)) => Err(error.into()),
        Err(_) => Err(format!("timed out after {} s", patience.as_secs()).into()),
    }
}
