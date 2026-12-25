use std::fmt::Write;

use serde::Serialize;

use crate::domain::attachment::Attachments;

/// One attachment of a Message in `--json`, whose fields only grow (ADR 0017).
#[derive(Serialize)]
pub struct AttachmentRow<'a> {
    /// What `attachment save` takes, from 1.
    number: usize,
    name: &'a str,
    /// In octets once decoded, as far as the size sent tells.
    size: u64,
}

pub fn rows(attachments: &Attachments) -> Vec<AttachmentRow<'_>> {
    (1..)
        .zip(attachments.iter())
        .map(|(number, a)| AttachmentRow {
            number,
            name: a.name,
            size: a.size,
        })
        .collect()
}

/// A line for each of `rows`, naming it as `attachment save` takes it.
pub fn text(message: &str, rows: &[AttachmentRow<'_>]) -> String {
    let mut text = String::new();
    for AttachmentRow { number, name, size } in rows {
        writeln!(
            text,
            "Attachment {number} of {message}: {name} ({size} bytes)"
        )
        .ok();
    }

    text
}
