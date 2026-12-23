use std::time::Duration;

use async_imap::{
    Client, Session,
    extensions::idle::IdleResponse,
    imap_proto::{NameAttribute, Response, Status},
};
use futures::TryStreamExt;

use super::{
    Error,
    connect::Transport,
    login, named_roles,
    open_folder::OpenFolder,
    opening::{Mode, Opening},
    pushed::Pushed,
    traced::Traced,
    wire_trace,
};
use crate::{
    account::config::Config,
    account::sign_in::SignIn,
    domain::address::Address,
    domain::counts::Counts,
    domain::folder::{Folder, Role},
    domain::folder_name::FolderName,
    domain::folder_name::INBOX,
    domain::sync_state::SyncState,
    domain::uid::Uid,
};

/// The raw `From` header rides along, for a `From` the server cannot parse,
/// and `References`, which a Thread is grouped by without Gmail's IDs.
const ITEMS: &str =
    "(UID FLAGS INTERNALDATE ENVELOPE BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM REFERENCES)])";

/// `ITEMS` with the Gmail IDs a body is cached under and a Thread is grouped
/// by, for a server that lists `X-GM-EXT-1`: anywhere else they are `BAD`.
const GMAIL_ITEMS: &str = concat!(
    "(UID FLAGS INTERNALDATE ENVELOPE X-GM-MSGID X-GM-THRID ",
    "BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM)])"
);

/// How often a server without `IDLE` is asked what changed.
const POLL: Duration = Duration::from_secs(60);

/// A Folder as `EXAMINE` or `SELECT` reports it.
#[derive(Clone)]
pub(super) struct Examined {
    pub(super) exists: u32,
    pub(super) state: SyncState,
    pub(super) opening: Opening,
}

/// One connection, signed in. The commands on a Folder's Messages are an
/// `OpenFolder`'s, which `open` returns.
pub struct ImapSession {
    pub(super) session: Session<Box<dyn Transport>>,
    pub(super) items: &'static str,
    /// The last open; a failed `SELECT` or `EXAMINE` leaves none (RFC 3501 6.3.1).
    open: Option<Examined>,
    /// Opens made on the wire, to tell one open of a Folder from the next.
    opens: u64,
    /// What the server announced during a command read by hand, not yet
    /// taken by `pushed`.
    pub(super) pending: Vec<Pushed>,
    /// The Account's, to tell its own Messages.
    pub(super) email: Address,
    pub(super) listed: Listed,
    gmail: bool,
}

/// What the server lists of `MOVE` (RFC 6851), `UIDPLUS` (RFC 4315) and
/// `IDLE` (RFC 2177); without `IDLE`, `idle` polls by `NOOP`.
#[derive(Clone, Copy)]
pub(super) struct Listed {
    pub(super) moves: bool,
    pub(super) uidplus: bool,
    idle: bool,
}

impl ImapSession {
    pub async fn connect(config: &Config, sign_in: &SignIn) -> Result<Self, Error> {
        tracing::info!("connecting to {}:{}", config.imap.host, config.imap.port);
        let greeted = async {
            let mut transport = super::connect::connect(&config.imap).await?;
            if wire_trace::enabled() {
                transport = Box::new(Traced::new(transport));
            }

            let mut client = Client::new(transport);
            let greeting = client
                .read_response()
                .await
                .map_err(|e| Error::Imap(e.into()))?
                .ok_or(Error::Closed)?;
            if let Some(text) = bye(greeting.parsed()) {
                return Err(Error::Bye(text));
            }

            Ok(client)
        };
        let client = tokio::time::timeout(super::connect::patience(), greeted)
            .await
            .map_err(|elapsed| super::connect::timed_out(&config.imap, elapsed))??;

        let mut session = login::sign_in(client, config, sign_in).await?;

        tracing::info!("logged in");
        let capabilities = session.capabilities().await?;
        let gmail = capabilities.has_str("X-GM-EXT-1");
        let listed = Listed {
            moves: capabilities.has_str("MOVE"),
            uidplus: capabilities.has_str("UIDPLUS"),
            idle: capabilities.has_str("IDLE"),
        };
        Ok(Self {
            session,
            items: if gmail { GMAIL_ITEMS } else { ITEMS },
            open: None,
            opens: 0,
            pending: Vec::new(),
            email: config.email.clone(),
            listed,
            gmail,
        })
    }

    /// Opens `folder` as `mode`, unless the open Folder covers it already:
    /// its open comes back then, with the counts it saw. Else as `reopen`.
    pub async fn open(
        &mut self,
        folder: &FolderName,
        mode: Mode,
    ) -> Result<Option<OpenFolder<'_>>, Error> {
        let covering = self
            .open
            .as_ref()
            .filter(|o| o.opening.covers(folder, mode));
        if let Some(examined) = covering.cloned() {
            return Ok(Some(OpenFolder::new(self, examined)));
        }

        self.reopen(folder, mode).await
    }

    /// `open` to read `uids`, which another connection may have told of: the
    /// server answers nothing for a Message newer than this one's open, so
    /// such a UID opens `folder` anew.
    pub async fn open_holding(
        &mut self,
        folder: &FolderName,
        uids: &[Uid],
    ) -> Result<Option<OpenFolder<'_>>, Error> {
        let next = self.open.as_ref().and_then(|o| o.state.uid_next);
        if uids.iter().all(|&uid| next.is_some_and(|next| uid < next)) {
            self.open(folder, Mode::Examine).await
        } else {
            self.reopen(folder, Mode::Examine).await
        }
    }

    /// Opens `folder` as `mode` on the wire, for this moment's counts, and
    /// drops what the server announced of the Folder open before. `None`
    /// when the server refused it: it no longer has the Folder.
    pub async fn reopen(
        &mut self,
        folder: &FolderName,
        mode: Mode,
    ) -> Result<Option<OpenFolder<'_>>, Error> {
        self.open = None;
        self.pushed();
        self.opens += 1;
        let mailbox = match mode {
            // A plain EXAMINE suffices: a CONDSTORE server sends HIGHESTMODSEQ with
            // every EXAMINE (RFC 7162 3.1.2.1), and `(CONDSTORE)` is BAD elsewhere.
            Mode::Examine => self.session.examine(folder).await,
            Mode::Select => self.session.select(folder).await,
        };
        let mailbox = match mailbox.map_err(Error::from) {
            Err(error) if error.refusal().is_some() => {
                tracing::warn!("{folder} is gone: {error}");
                return Ok(None);
            }
            mailbox => mailbox?,
        };

        // async-imap answers an open the connection dropped in with an empty
        // Folder; taken for a new UIDVALIDITY, it would drop queued changes.
        // Its own `noop` misses the drop too.
        if mailbox.uid_validity.is_none() {
            self.session.run_command_and_check_ok("NOOP").await?;
        }

        let opening = Opening::new(folder.clone(), mode, self.opens);
        let examined = opened(&mailbox, opening);
        self.open = Some(examined.clone());
        Ok(Some(OpenFolder::new(self, examined)))
    }

    /// The Folder `opening` opened, while no other open came since.
    pub fn resume(&mut self, opening: &Opening) -> Option<OpenFolder<'_>> {
        let examined = self
            .open
            .as_ref()
            .filter(|o| o.opening == *opening)?
            .clone();
        Some(OpenFolder::new(self, examined))
    }

    /// Saves `message` to the Folder named `folder`, flagged `\Seen`.
    pub async fn append(&mut self, folder: &FolderName, message: &[u8]) -> Result<(), Error> {
        self.session
            .append(folder, Some("(\\Seen)"), None, message)
            .await?;
        tracing::info!("saved a copy to {folder}");
        Ok(())
    }

    /// Gmail, which keeps a copy of each Message sent over SMTP itself.
    pub const fn gmail(&self) -> bool {
        self.gmail
    }

    /// Every Folder the server lists that can be opened.
    pub async fn folders(&mut self) -> Result<Vec<Folder<()>>, Error> {
        let names = self.session.list(Some(""), Some("*")).await?;
        let names: Vec<_> = names.try_collect().await?;
        let mut folders: Vec<_> = names
            .iter()
            .filter(|name| !name.attributes().contains(&NameAttribute::NoSelect))
            .map(|name| Folder::new((), name.name(), role(name.attributes())))
            .collect();
        // A `LIST` cut short by a dropped connection ends as if complete,
        // and every server lists INBOX (RFC 3501 5.1).
        if !folders
            .iter()
            .any(|f| f.name.as_str().eq_ignore_ascii_case(INBOX))
        {
            return Err(Error::Closed);
        }

        named_roles::fill(&mut folders);
        tracing::info!("listed {} Folders", folders.len());
        Ok(folders)
    }

    /// The Unread and all Messages in a Folder other than the examined one,
    /// by one `STATUS`.
    pub async fn counts_in(&mut self, folder: &FolderName) -> Result<Counts, Error> {
        let status = self.session.status(folder, "(UNSEEN MESSAGES)").await?;
        let count = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
        Ok(Counts {
            unread: status.unseen.map_or(0, count),
            total: count(status.exists),
        })
    }

    /// The `UIDNEXT` and the Message count of a Folder other than the
    /// examined one, by one `STATUS`.
    pub async fn uid_next_and_count_in(
        &mut self,
        folder: &FolderName,
    ) -> Result<(Option<Uid>, u32), Error> {
        let status = self.session.status(folder, "(UIDNEXT MESSAGES)").await?;
        Ok((status.uid_next.map(Uid::new), status.exists))
    }

    /// What the server announced during earlier commands, in order.
    pub fn pushed(&mut self) -> Vec<Pushed> {
        Pushed::queued(&self.session, &mut self.pending);
        std::mem::take(&mut self.pending)
    }

    /// Waits in `IDLE` for the server to announce a change, at most `period`
    /// and no longer than `stop` takes; empty when none came.
    pub async fn idle(
        self,
        period: Duration,
        stop: impl Future<Output = ()>,
    ) -> Result<(Self, Vec<Pushed>), Error> {
        if !self.listed.idle {
            return self.poll(period, stop).await;
        }

        let Self {
            session,
            items,
            open,
            opens,
            pending,
            email,
            listed,
            gmail,
        } = self;
        let mut handle = session.idle();
        handle.init().await?;
        let first = {
            let (wait, _stop) = handle.wait_with_timeout(period);
            // The library's own timeout restarts on every keepalive line.
            tokio::select! {
                response = wait => response?,
                () = tokio::time::sleep(period) => IdleResponse::Timeout,
                () = stop => IdleResponse::ManualInterrupt,
            }
        };

        let mut server = Self {
            session: handle.done().await?,
            items,
            open,
            opens,
            pending: Vec::new(),
            email,
            listed,
            gmail,
        };

        let mut pushed = pending;
        if let IdleResponse::NewData(response) = &first {
            if let Some(text) = bye(response.parsed()) {
                return Err(Error::Bye(text));
            }

            pushed.extend(Pushed::from_response(response.parsed()));
        }

        // The rest of the burst came in before the server answered `DONE`.
        pushed.extend(server.pushed());
        Ok((server, pushed))
    }

    /// `idle` for a server without `IDLE`: a `NOOP` after `POLL`, or once
    /// `stop` is done, collects what changed meanwhile.
    async fn poll(
        mut self,
        period: Duration,
        stop: impl Future<Output = ()>,
    ) -> Result<(Self, Vec<Pushed>), Error> {
        tokio::select! {
            () = tokio::time::sleep(period.min(POLL)) => {}
            () = stop => {}
        }

        self.session.noop().await?;
        let pushed = self.pushed();
        Ok((self, pushed))
    }
}

fn opened(mailbox: &async_imap::types::Mailbox, opening: Opening) -> Examined {
    Examined {
        opening,
        exists: mailbox.exists,
        state: SyncState {
            uid_validity: mailbox.uid_validity.unwrap_or_default(),
            uid_next: mailbox.uid_next.map(Uid::new),
            highest_modseq: mailbox.highest_modseq,
        },
    }
}

/// The special use `LIST` gave a Folder, if one Postal lists apart.
fn role(attributes: &[NameAttribute<'_>]) -> Option<Role> {
    attributes.iter().find_map(|attribute| match attribute {
        NameAttribute::Flagged => Some(Role::Starred),
        NameAttribute::Sent => Some(Role::Sent),
        NameAttribute::Drafts => Some(Role::Drafts),
        NameAttribute::Archive => Some(Role::Archive),
        NameAttribute::All => Some(Role::All),
        NameAttribute::Junk => Some(Role::Spam),
        NameAttribute::Trash => Some(Role::Trash),
        _ => None,
    })
}

fn bye(response: &Response<'_>) -> Option<String> {
    match response {
        Response::Data {
            status: Status::Bye,
            outcome,
        } => Some(
            outcome
                .information
                .as_deref()
                .unwrap_or_default()
                .to_owned(),
        ),
        _ => None,
    }
}
