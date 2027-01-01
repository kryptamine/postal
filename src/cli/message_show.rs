use std::{borrow::Cow, error::Error, fmt::Write};

use serde::Serialize;

use crate::{
    account::xdg,
    cache::Reader,
    cli::accounts,
    cli::answer::{Answer, Answers},
    cli::args::MessageShow,
    cli::attachment_rows::{self, AttachmentRow},
    cli::ids,
    cli::plain_body::{self, MISSING},
    domain::labels::Labels,
    domain::modified_utf7,
    domain::thread::Key,
    render::header_date,
};

/// The Message of `--json`, whose fields only grow (ADR 0017).
#[derive(Serialize)]
struct Row<'a> {
    message: &'a str,
    thread: String,
    account: &'a str,
    /// `null` for one only its Thread in All Mail held.
    folder: Option<Cow<'a, str>>,
    from: &'a str,
    /// `To`, then `Cc`, joined by commas.
    recipients: &'a str,
    subject: &'a str,
    /// RFC 3339.
    date: String,
    /// In the order of their names; empty outside Gmail.
    labels: &'a Labels,
    attachments: Vec<AttachmentRow<'a>>,
    /// `null` for a body not in the Cache.
    body: Option<String>,
}

impl Answers for MessageShow {
    fn answer(&self) -> Result<Answer, Box<dyn Error>> {
        let emails = accounts::emails()?;
        let (account, key) = ids::parse_message(&self.id, &emails)?;
        let reader = Reader::open(&xdg::cache_dir()?)?;
        let kept = reader
            .message(account, key)?
            .ok_or_else(|| format!("the Cache holds no Message {}", self.id))?;

        let row = Row {
            message: &self.id,
            thread: ids::thread(&Key::new(account.to_owned(), kept.thread, kept.root, key)),
            account,
            folder: (kept.on_server.as_ref())
                .map(|held| modified_utf7::decode(held.message.folder.as_str())),
            from: &kept.from,
            recipients: &kept.to,
            subject: &kept.subject,
            date: kept.received.to_rfc3339(),
            labels: &kept.labels,
            attachments: attachment_rows::rows(&kept.attachments),
            body: kept.raw.as_deref().map(plain_body::plain),
        };

        let mut text = format!(
            "From: {}\nRecipients: {}\nDate: {}\nSubject: {}\nThread: {}\n",
            row.from,
            row.recipients,
            header_date::date(&kept.received).as_str(),
            row.subject,
            row.thread
        );
        if !row.labels.is_empty() {
            writeln!(text, "Labels: {}", row.labels.joined()).ok();
        }

        text.push_str(&attachment_rows::text(&self.id, &row.attachments));
        writeln!(text, "\n{}", row.body.as_deref().unwrap_or(MISSING)).ok();
        Ok(Answer::new(&[&row], text)?)
    }
}
