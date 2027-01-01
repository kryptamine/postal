//! The integration tests as one binary, so `support` compiles and links once
//! rather than once per file. `autotests` is off: a new file is declared here.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking"
)]

mod support;

mod accounts;
mod architecture;
mod attach;
mod attachment_save;
mod attachments;
mod avatars;
mod backfill;
mod body_index;
mod browser_view;
mod cache;
mod clicks;
mod compose;
mod compose_from;
mod config;
mod contacts;
mod correspondent_list;
mod create_labels;
mod delete;
mod drafts;
mod edge_pager;
mod editor_view;
mod folder_sync;
mod folders;
mod forward;
mod frame_rows;
mod help;
mod highlight;
mod highlight_wraps;
mod html_preview;
mod icloud;
mod icons;
mod idle;
mod inbox;
mod label_colours;
mod label_search;
mod label_sync;
mod labels;
mod layout_text;
mod links;
mod log;
mod login;
mod mail_commands;
mod mail_corpus;
mod mailto;
mod mark_read;
mod markdown;
mod mcp;
mod microsoft;
mod migrations;
mod mouse;
mod r#move;
mod notify;
mod nvim;
mod other_provider;
mod outbox;
mod pager;
mod picks;
mod preview;
mod private_dirs;
mod put_labels;
mod quotes;
mod reading;
mod reconnect;
mod release;
mod rendered_buttons;
mod rendered_fit;
mod rendered_frames;
mod rendered_images;
mod rendered_lines;
mod rendered_text;
mod rendered_titles;
mod rendered_view;
mod reply;
mod resize;
mod search;
mod search_operators;
mod secrets;
mod settings;
mod setup_mailto;
mod sign_in;
mod signature;
mod snippets;
mod spare_process;
mod star;
mod sync_model;
mod takeover;
mod terminal_background;
mod thread_elsewhere;
mod thread_show;
mod threads;
mod update;
mod usage;
mod version;
mod window;
