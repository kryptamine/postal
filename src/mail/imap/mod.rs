//! The IMAP boundary; bodies are fetched with `BODY.PEEK`.

mod attachments;
mod attributes;
mod bodies;
mod body_plan;
mod connect;
mod encoding;
mod error;
mod file_name;
mod gmail_labels;
mod header;
mod inline_parts;
mod login;
mod moved;
mod moved_uids;
mod named_roles;
mod new_messages;
mod open_folder;
mod opening;
mod origin;
mod pushed;
mod quoted;
mod session;
mod tagged;
mod text_part;
mod traced;
mod uid_set;
mod wire_trace;
mod xoauth2;

pub use error::Error;
pub use moved::Moved;
pub use open_folder::OpenFolder;
pub use opening::{Mode, Opening};
pub use pushed::Pushed;
pub use session::ImapSession;
