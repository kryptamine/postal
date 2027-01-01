mod cached_uids;
mod changes;
mod connection;
pub mod discover;
pub mod edge_pager;
mod fetch;
pub mod folder_sync;
mod imap;
pub mod login;
mod outbox;
mod passes;
mod poll;
mod role_folder;
pub mod routes;
mod sequence_numbers;
pub mod status;
pub mod steering;
pub mod sync;
mod takeover;
pub mod update;
mod watch;

pub use connection::{outage, refresh, serve};
pub use fetch::{
    attachment_fetch, awaited_parts, backfill, body_fetch, fetch_requests, inline_fetch,
    lone_attachment, unfetched,
};
pub use outbox::outbox_flush;
pub use takeover::{handover, held, sync_lock};
pub use watch::arrival;
