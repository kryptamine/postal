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
    cli::accounts,
    cli::answer::{Answer, Answers},
    cli::args::AttachmentSave,
    cli::ids,
    cli::patience::{patience, timed_out},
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
        let emails = accounts::emails()?;
        let (account, key) = ids::parse_message(&self.id, &emails)?;
        let kept = Reader::open(&xdg::cache_dir()?)?
            .message(account, key)?
            .ok_or_else(|| format!("the Cache holds no Message {}", self.id))?;
        let (index, attachment) = (kept.attachments.iter().enumerate())
            .find(|(index, _)| index + 1 == self.number)
            .ok_or_else(|| format!("{} has no attachment {}", self.id, self.number))?;
        let held = (kept.on_server.as_ref()).ok_or_else(|| {
            format!(
                "{} is known only from its Thread: an open Postal has yet to fetch its Folder",
                self.id
            )
        })?;
        let dir = match &self.dir {
            Some(dir) => path::absolute(dir)?,
            None => xdg::download_dir()?,
        };

        let bytes = fetch(&accounts::config(account)?, held, index)?;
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
    let signed_out = || accounts::signed_out(config.email.as_str());
    let sign_in = SignIn::stored(config, &xdg::config_dir()?)?.ok_or_else(signed_out)?;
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
        Ok(Err(error)) if error.signed_out() => Err(signed_out().into()),
        Ok(Err(error)) => Err(error.into()),
        Err(_) => Err(timed_out(patience).into()),
    }
}
