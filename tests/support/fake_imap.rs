//! A scriptable IMAP server inside the test process, on `127.0.0.1:0`.
//! It serves an Inbox the test can change between runs and records every
//! command the client sends.

use std::{
    net::Ipv4Addr,
    num::NonZeroU32,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use imap_next::{
    imap_types::{
        command::{Command, CommandBody},
        core::Tag,
        flag::{Flag, FlagFetch},
        mailbox::Mailbox,
        response::{Code, CodeOther, CommandContinuationRequest, Data, Greeting, Status},
    },
    server::{Event, Options, Server},
    stream::Stream,
};
use tokio::net::{TcpListener, TcpStream};

use super::relay::relay;

mod appends;
mod auth;
mod fetch;
mod labels;
mod message;
mod moves;
mod respond;
mod stall;
mod store;
mod view;

pub use auth::xoauth2;
use auth::{finish_authenticate, login, start_authenticate};
pub use message::FakeMessage;
use respond::respond;
pub use stall::Stall;
use stall::{wait_unless_command_stalled, wait_unless_stalled};
use view::View;

pub const EMAIL: &str = "me@example.com";
/// The OAuth access token `AUTHENTICATE XOAUTH2` accepts.
pub const ACCESS_TOKEN: &str = "ya29.fakeAccessToken";
/// The app-specific password `LOGIN` accepts, as iCloud formats one.
pub const APP_PASSWORD: &str = "abcd-efgh-ijkl-mnop";
/// The user `LOGIN` accepts unless told otherwise: the name part of `EMAIL`.
pub const LOGIN_USER: &str = "me";

/// The UID of the first Message given to `FakeImap::start`; the rest follow.
pub const FIRST_UID: u32 = 101;

/// The `X-GM-MSGID` of the first Message delivered; the rest follow. Past
/// `u32`, as Gmail's are.
pub const FIRST_MSGID: u64 = 1_800_000_000_000_000_001;

/// The `X-GM-THRID` of `FakeMessage::in_thread(0)`; the rest follow.
pub const FIRST_THRID: u64 = 1_700_000_000_000_000_001;

/// How the server turns clients away until `FakeImap::recover`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outage {
    /// Each connection is closed before the greeting.
    Offline,
    /// Each connection is greeted with `BYE [UNAVAILABLE]`, as Gmail does
    /// while a backend is down.
    Bye,
    /// Every sign-in is answered `NO [THROTTLED]`.
    Throttled,
    /// Every sign-in is answered `NO [AUTHENTICATIONFAILED]`, as for a
    /// revoked access token.
    Revoked,
    /// Every sign-in is answered as Outlook does for a mailbox whose IMAP is
    /// closed: the token accepted, the session refused.
    Unconnected,
}

/// Which commands `FakeImap::refuse` answers with `NO`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Fetch,
    Search,
    /// Every `FETCH` in the Folder of this name.
    FetchIn(&'static str),
    /// Every `FETCH` of a body or a section of one, `NO [OVERQUOTA]` as
    /// Gmail answers once the day's download is spent.
    OverQuota,
    Append,
    /// Every `UID STORE`, of a flag or of `\Deleted` ahead of an expunge.
    Store,
    /// Every `STORE` of the label of this name, with `BAD` as Gmail does for
    /// a name it keeps to itself.
    Label(&'static str),
    /// Every `STATUS` of the Folder of this name.
    Status(&'static str),
    /// Every `EXAMINE` or `SELECT` of the Folder of this name, answered as
    /// Gmail does a client over its bandwidth.
    Open(&'static str),
}

struct Stored {
    uid: u32,
    msgid: u64,
    modseq: u64,
    message: FakeMessage,
    /// Flagged `\Deleted`, for a `UID EXPUNGE` to take.
    deleted: bool,
}

impl Stored {
    fn thrid(&self) -> u64 {
        self.message.thread.map_or(self.msgid, |t| FIRST_THRID + t)
    }
}

pub const INBOX: &str = "INBOX";

/// One mailbox the server lists.
struct Folder {
    name: String,
    /// As `LIST` sends them, such as `\\Sent` or `\\Noselect`.
    attributes: Vec<&'static str>,
    uid_validity: u32,
    uid_next: u32,
    /// `None` serves the Folder without CONDSTORE.
    highest_modseq: Option<u64>,
    messages: Vec<Stored>,
    /// Gmail's All Mail: every delivery but to Trash and Spam lands here too.
    mirrors: bool,
    /// How far behind the UID assigned next the `UIDNEXT` of an open lags.
    uid_next_lag: u32,
    /// Messages delivered and expunged since the last announcement, which
    /// it tells as an `EXISTS` and an `EXPUNGE` each.
    fleeting: u32,
}

impl Folder {
    fn new(name: &str, attributes: &[&'static str]) -> Self {
        Self {
            name: name.to_owned(),
            attributes: attributes.to_vec(),
            uid_validity: 1,
            uid_next: FIRST_UID,
            highest_modseq: Some(1),
            messages: Vec::new(),
            mirrors: false,
            uid_next_lag: 0,
            fleeting: 0,
        }
    }

    fn bump(&mut self) -> u64 {
        let next = self.highest_modseq.unwrap_or_default() + 1;
        self.highest_modseq = self.highest_modseq.map(|_| next);
        next
    }

    /// Appends `message` under the next UID and returns that UID.
    fn push(&mut self, msgid: u64, message: FakeMessage) -> u32 {
        let uid = self.uid_next;
        let modseq = self.bump();
        self.uid_next += 1;
        self.messages.push(Stored {
            uid,
            msgid,
            modseq,
            message,
            deleted: false,
        });
        uid
    }

    fn trash(&self) -> bool {
        self.attributes.contains(&"\\Trash")
    }

    /// Kept out of All Mail: Trash, Spam and All Mail itself.
    fn apart(&self) -> bool {
        self.mirrors || self.attributes.contains(&"\\Trash") || self.attributes.contains(&"\\Junk")
    }

    fn stored(&mut self, uid: u32) -> &mut Stored {
        self.messages.iter_mut().find(|m| m.uid == uid).unwrap()
    }
}

/// What the server lists beside `UIDPLUS`, which is always listed.
struct Listed {
    moves: bool,
    /// Without it, `IDLE` is refused with `BAD`.
    idle: bool,
}

struct Inbox {
    /// The Inbox first.
    folders: Vec<Folder>,
    next_msgid: u64,
    /// Advertises `X-GM-EXT-1` and answers Gmail's items of a `FETCH`.
    gmail: bool,
    listed: Listed,
    /// The user name `LOGIN` takes with `APP_PASSWORD`.
    login_user: &'static str,
    /// Every stall in force: a command any of them covers waits.
    stalls: Vec<Stall>,
    /// UIDs whose body, whole or any section of it, a `UID FETCH` is answered
    /// `NO` for, as Gmail does for a Message it cannot serve.
    refused: Vec<u32>,
    refusals: Vec<Refusal>,
    outage: Option<Outage>,
    /// Bumped to drop every connection open before.
    cut: u64,
    /// The `cut` each connection being served opened under.
    open: Vec<u64>,
    /// Each `APPEND`'s Folder and Message, in order.
    appended: Vec<(String, String)>,
    /// Drops the connection on each `APPEND` instead of answering it.
    cut_appends: bool,
    /// Follows each body a `UID FETCH` answers with a `FETCH` of that
    /// Message's UID and flags alone.
    flags_after_bodies: bool,
}

impl Inbox {
    fn deliver(&mut self, folder: &str, message: FakeMessage) -> u32 {
        let msgid = self.next_msgid;
        self.next_msgid += 1;
        if !self.folder_mut(folder).apart() {
            for all in self.folders.iter_mut().filter(|f| f.mirrors) {
                all.push(msgid, message.clone());
            }
        }

        self.folder_mut(folder).push(msgid, message)
    }

    fn folder(&self, name: &str) -> Option<&Folder> {
        self.folders.iter().find(|f| f.name == name)
    }

    fn folder_mut(&mut self, name: &str) -> &mut Folder {
        self.folders.iter_mut().find(|f| f.name == name).unwrap()
    }

    fn inbox(&mut self) -> &mut Folder {
        self.folder_mut(INBOX)
    }
}

pub struct FakeImap {
    pub port: u16,
    commands: Arc<Mutex<Vec<String>>>,
    inbox: Arc<Mutex<Inbox>>,
}

impl FakeImap {
    /// As `start`, with an empty All Mail for the background passes to read:
    /// they would bring the Inbox's older pages, or hold a Backfill behind a stall.
    pub fn start_left_alone(messages: Vec<FakeMessage>) -> Self {
        let server = Self::start(messages);
        server.add_folder("[Gmail]/All Mail", &["\\All"], Vec::new());
        server
    }

    /// The Inbox holds `messages` in sequence order: the first is sequence number 1.
    pub fn start(messages: Vec<FakeMessage>) -> Self {
        let std_listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = std_listener.local_addr().unwrap().port();
        std_listener.set_nonblocking(true).unwrap();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let inbox = Arc::new(Mutex::new(Inbox {
            folders: vec![Folder::new(INBOX, &[])],
            next_msgid: FIRST_MSGID,
            gmail: true,
            listed: Listed {
                moves: true,
                idle: true,
            },
            login_user: LOGIN_USER,
            stalls: Vec::new(),
            outage: None,
            refused: Vec::new(),
            refusals: Vec::new(),
            cut: 0,
            open: Vec::new(),
            appended: Vec::new(),
            cut_appends: false,
            flags_after_bodies: false,
        }));
        let server = Self {
            port,
            commands: Arc::clone(&commands),
            inbox: Arc::clone(&inbox),
        };

        for message in messages {
            server.deliver(message);
        }

        thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(accept(std_listener, commands, inbox));
        });

        server
    }

    /// Each command as the client sent it, without its tag.
    pub fn commands(&self) -> Vec<String> {
        self.commands.lock().unwrap().clone()
    }

    /// The `FETCH`es by sequence number, as the first fetch and a page of
    /// older Messages send.
    pub fn sequence_fetches(&self) -> Vec<String> {
        let commands = self.commands().into_iter();
        commands.filter(|c| c.starts_with("FETCH ")).collect()
    }

    pub fn clear_commands(&self) {
        self.commands.lock().unwrap().clear();
    }

    /// As `clear_commands` once Postal has quit: what it sent last may still
    /// be on its way, and would count as the next run's.
    pub fn forget_last_run(&self) {
        while !self.inbox.lock().unwrap().open.is_empty() {
            thread::sleep(Duration::from_millis(5));
        }

        self.clear_commands();
    }

    /// Appends a Message to the Inbox with the next UID and returns that UID.
    pub fn deliver(&self, message: FakeMessage) -> u32 {
        self.deliver_to(INBOX, message)
    }

    /// As `deliver`, to the Folder named `folder`, and a copy to All Mail if
    /// listed, unless `folder` is Trash or Spam.
    pub fn deliver_to(&self, folder: &str, message: FakeMessage) -> u32 {
        self.inbox.lock().unwrap().deliver(folder, message)
    }

    /// Lists a new Folder after the others, holding `messages` in sequence
    /// order; `attributes` as `LIST` sends them, such as `\\Sent`.
    pub fn add_folder(&self, name: &str, attributes: &[&'static str], messages: Vec<FakeMessage>) {
        self.inbox
            .lock()
            .unwrap()
            .folders
            .push(Folder::new(name, attributes));
        for message in messages {
            self.deliver_to(name, message);
        }
    }

    /// Lists Gmail's All Mail as `name`: a copy of every Message delivered,
    /// before or after, but those in Trash and Spam, under the same `X-GM-MSGID`.
    pub fn add_all_mail(&self, name: &str) {
        let mut inbox = self.inbox.lock().unwrap();
        let mut all = Folder::new(name, &["\\All"]);
        all.mirrors = true;
        let mut copies: Vec<_> = inbox
            .folders
            .iter()
            .filter(|f| !f.apart())
            .flat_map(|f| &f.messages)
            .map(|m| (m.msgid, m.message.clone()))
            .collect();
        copies.sort_by_key(|&(msgid, _)| msgid);
        for (msgid, message) in copies {
            all.push(msgid, message);
        }

        inbox.folders.push(all);
        drop(inbox);
    }

    pub fn lists(&self, folder: &str) -> bool {
        self.inbox.lock().unwrap().folder(folder).is_some()
    }

    /// Deletes the Folder, as another client may.
    pub fn remove_folder(&self, name: &str) {
        self.inbox
            .lock()
            .unwrap()
            .folders
            .retain(|f| f.name != name);
    }

    pub fn expunge(&self, uid: u32) {
        self.expunge_range(uid..=uid);
    }

    /// Expunges every UID in `uids` at once, so one IDLE announces them all.
    pub fn expunge_range(&self, uids: std::ops::RangeInclusive<u32>) {
        let mut state = self.inbox.lock().unwrap();
        let inbox = state.inbox();
        inbox.bump();
        inbox.messages.retain(|m| !uids.contains(&m.uid));
        drop(state);
    }

    /// Flags `uid` `\Deleted` and leaves it there, as a client does on a
    /// server without `UIDPLUS`.
    pub fn flag_deleted(&self, uid: u32) {
        self.inbox.lock().unwrap().inbox().stored(uid).deleted = true;
    }

    pub fn set_seen(&self, uid: u32, seen: bool) {
        let mut state = self.inbox.lock().unwrap();
        let inbox = state.inbox();
        let modseq = inbox.bump();
        let stored = inbox.stored(uid);
        stored.modseq = modseq;
        stored.message.seen = seen;
        drop(state);
    }

    /// As `set_seen` of `uid` and `deliver` of `message` at once, so one
    /// IDLE announces both; the new Message's UID.
    pub fn set_seen_and_deliver(&self, uid: u32, seen: bool, message: FakeMessage) -> u32 {
        let mut state = self.inbox.lock().unwrap();
        let msgid = state.next_msgid;
        state.next_msgid += 1;
        let inbox = state.inbox();
        let modseq = inbox.bump();
        let stored = inbox.stored(uid);
        stored.modseq = modseq;
        stored.message.seen = seen;
        let new = inbox.push(msgid, message);
        drop(state);
        new
    }

    /// As `deliver`, with the Inbox opened as Gmail may open it a moment
    /// after a delivery: its `UIDNEXT`, only predicted, not yet past the new UID.
    pub fn deliver_ahead_of_uid_next(&self, message: FakeMessage) -> u32 {
        let uid = self.deliver(message);
        self.inbox.lock().unwrap().inbox().uid_next_lag += 1;
        uid
    }

    /// A Message that reaches the Inbox and is expunged before an idling
    /// client hears of it, as a server-side filter may.
    pub fn deliver_fleeting(&self) {
        let mut state = self.inbox.lock().unwrap();
        let inbox = state.inbox();
        inbox.uid_next += 1;
        inbox.bump();
        inbox.fleeting += 1;
        drop(state);
    }

    pub fn seen(&self, folder: &str, uid: u32) -> bool {
        self.inbox
            .lock()
            .unwrap()
            .folder_mut(folder)
            .stored(uid)
            .message
            .seen
    }

    /// As another client stars it, or takes the star off.
    pub fn set_starred(&self, uid: u32, starred: bool) {
        let mut state = self.inbox.lock().unwrap();
        let inbox = state.inbox();
        let modseq = inbox.bump();
        let stored = inbox.stored(uid);
        stored.modseq = modseq;
        stored.message.starred = starred;
        drop(state);
    }

    pub fn starred(&self, folder: &str, uid: u32) -> bool {
        self.inbox
            .lock()
            .unwrap()
            .folder_mut(folder)
            .stored(uid)
            .message
            .starred
    }

    pub fn answered(&self, folder: &str, uid: u32) -> bool {
        self.inbox
            .lock()
            .unwrap()
            .folder_mut(folder)
            .stored(uid)
            .message
            .answered
    }

    pub fn msgid(&self, uid: u32) -> u64 {
        self.inbox.lock().unwrap().inbox().stored(uid).msgid
    }

    /// The subjects of the Messages in `folder`, in sequence order.
    pub fn subjects(&self, folder: &str) -> Vec<String> {
        let inbox = self.inbox.lock().unwrap();
        let subjects = inbox.folder(folder).unwrap().messages.iter();
        let subjects = subjects.map(|m| m.message.subject.clone()).collect();
        drop(inbox);
        subjects
    }

    /// Each Message of `folder` as its UID and subject, in sequence order.
    pub fn listing(&self, folder: &str) -> Vec<(u32, String)> {
        let inbox = self.inbox.lock().unwrap();
        let messages = inbox.folder(folder).unwrap().messages.iter();
        let listing = messages
            .map(|m| (m.uid, m.message.subject.clone()))
            .collect();
        drop(inbox);
        listing
    }

    /// Expunges the Message at `uid` in `folder` and returns it, for another
    /// client's move to deliver elsewhere.
    pub fn take(&self, folder: &str, uid: u32) -> FakeMessage {
        let mut inbox = self.inbox.lock().unwrap();
        let folder = inbox.folder_mut(folder);
        folder.bump();
        let at = folder.messages.iter().position(|m| m.uid == uid).unwrap();
        let taken = folder.messages.remove(at).message;
        drop(inbox);
        taken
    }

    /// Expunges every Message of `folder`, as emptying Trash elsewhere does.
    pub fn empty(&self, folder: &str) {
        let mut inbox = self.inbox.lock().unwrap();
        let folder = inbox.folder_mut(folder);
        folder.bump();
        folder.messages.clear();
        drop(inbox);
    }

    /// Each Message saved by `APPEND`, with the Folder it was saved to.
    pub fn appended(&self) -> Vec<(String, String)> {
        self.inbox.lock().unwrap().appended.clone()
    }

    /// Drops the connection on each `APPEND` from now on, or answers again.
    pub fn cut_appends(&self, cut: bool) {
        self.inbox.lock().unwrap().cut_appends = cut;
    }

    /// Serves later connections without `MOVE`, as a `UID COPY`, `\Deleted`
    /// and `UID EXPUNGE` stand in for it.
    pub fn without_move(&self) {
        self.inbox.lock().unwrap().listed.moves = false;
    }

    /// Serves later connections as a server without Gmail's extensions.
    pub fn without_gmail(&self) {
        self.inbox.lock().unwrap().gmail = false;
    }

    /// Serves later connections without `IDLE`.
    pub fn without_idle(&self) {
        self.inbox.lock().unwrap().listed.idle = false;
    }

    /// Takes `LOGIN` only as `user` from now on.
    pub fn login_as(&self, user: &'static str) {
        self.inbox.lock().unwrap().login_user = user;
    }

    /// Serves later connections as iCloud's IMAP does: no Gmail extensions
    /// and no `MOVE`, and Folders named for their use with no special-use
    /// attribute, as iCloud lists them without SPECIAL-USE.
    pub fn as_icloud(&self) {
        {
            let mut inbox = self.inbox.lock().unwrap();
            inbox.gmail = false;
            inbox.listed.moves = false;
        }

        for name in [
            "Sent Messages",
            "Drafts",
            "Junk",
            "Deleted Messages",
            "Archive",
        ] {
            self.add_folder(name, &[], Vec::new());
        }
    }

    /// Serves every Folder as a server without CONDSTORE: no `HIGHESTMODSEQ`.
    pub fn without_condstore(&self) {
        for folder in &mut self.inbox.lock().unwrap().folders {
            folder.highest_modseq = None;
        }
    }

    /// Replaces the Inbox under a new UIDVALIDITY, its UIDs starting at 1.
    pub fn renumber(&self, messages: Vec<FakeMessage>) {
        self.renumber_folder(INBOX, messages);
    }

    /// As `renumber`, for the Folder named `folder`.
    pub fn renumber_folder(&self, folder: &str, messages: Vec<FakeMessage>) {
        // Under one lock: an IDLE amid the deliveries would announce the
        // Folder emptied, and Postal ask for other UIDs than the test awaits.
        let mut state = self.inbox.lock().unwrap();
        let renumbered = state.folder_mut(folder);
        renumbered.uid_validity += 1;
        renumbered.uid_next = 1;
        renumbered.messages.clear();
        for message in messages {
            state.deliver(folder, message);
        }
    }

    /// Puts `folder` under a new UIDVALIDITY with the Messages it has, their
    /// UIDs and mod-sequences counted from 1 again.
    pub fn renumber_in_place(&self, folder: &str) {
        let mut state = self.inbox.lock().unwrap();
        let renumbered = state.folder_mut(folder);
        renumbered.uid_validity += 1;
        renumbered.uid_next = 1;
        renumbered.highest_modseq = Some(1);
        for stored in std::mem::take(&mut renumbered.messages) {
            renumbered.push(stored.msgid, stored.message);
        }

        drop(state);
    }

    /// Stalls as `stall` says, in place of any stall in force.
    pub fn stall(&self, stall: Stall) {
        self.inbox.lock().unwrap().stalls = vec![stall];
    }

    /// Stalls as `stall` says, beside the stalls in force.
    pub fn also_stall(&self, stall: Stall) {
        self.inbox.lock().unwrap().stalls.push(stall);
    }

    pub fn release(&self) {
        self.inbox.lock().unwrap().stalls.clear();
    }

    /// Drops every open connection and turns new ones away as `outage` says.
    /// Returns once they are all gone, so no later command reaches one.
    pub fn fail(&self, outage: Outage) {
        let cut = {
            let mut inbox = self.inbox.lock().unwrap();
            inbox.outage = Some(outage);
            inbox.cut += 1;
            inbox.cut
        };

        while self
            .inbox
            .lock()
            .unwrap()
            .open
            .iter()
            .any(|&open| open < cut)
        {
            thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn recover(&self) {
        self.inbox.lock().unwrap().outage = None;
    }

    /// Tells each Message's flags again after its body, in a `FETCH` of its
    /// own with the UID, as Gmail tells a flag another connection changed.
    pub fn tell_flags_after_bodies(&self) {
        self.inbox.lock().unwrap().flags_after_bodies = true;
    }

    pub fn refuse_body(&self, uid: u32) {
        self.inbox.lock().unwrap().refused.push(uid);
    }

    /// Answers every command `refusal` names with a plain `NO`, until `accept`.
    pub fn refuse(&self, refusal: Refusal) {
        self.inbox.lock().unwrap().refusals = vec![refusal];
    }

    /// As `refuse`, beside the refusals in force.
    pub fn also_refuse(&self, refusal: Refusal) {
        self.inbox.lock().unwrap().refusals.push(refusal);
    }

    pub fn accept(&self) {
        self.inbox.lock().unwrap().refusals.clear();
    }
}

/// Serves each client through a relay, until the listener fails.
async fn accept(
    std_listener: std::net::TcpListener,
    commands: Arc<Mutex<Vec<String>>>,
    inbox: Arc<Mutex<Inbox>>,
) {
    let listener = TcpListener::from_std(std_listener).unwrap();
    let inner = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let inner_address = inner.local_addr().unwrap();
    loop {
        let Ok((client, _)) = listener.accept().await else {
            return;
        };

        if inbox.lock().unwrap().outage == Some(Outage::Offline) {
            drop(client);
            continue;
        }

        let (to_fake, accepted) = tokio::join!(TcpStream::connect(inner_address), inner.accept());
        let (to_fake, (fake_side, _)) = (to_fake.unwrap(), accepted.unwrap());
        // Nagle's algorithm against Linux's delayed ACK stalls each reply line 40ms.
        for stream in [&client, &to_fake, &fake_side] {
            stream.set_nodelay(true).unwrap();
        }

        tokio::spawn(serve(Stream::insecure(fake_side), Arc::clone(&inbox)));
        let commands = Arc::clone(&commands);
        let inbox = Arc::clone(&inbox);
        let gmail = inbox.lock().unwrap().gmail;
        let record = move |command| commands.lock().unwrap().push(command);
        let items = move |folder: &str, uid| labels::items(&inbox.lock().unwrap(), folder, uid);

        tokio::spawn(relay(client, to_fake, record, gmail.then_some(items)));
    }
}

/// Counts a connection in `Inbox::open` while it is served.
struct Open {
    inbox: Arc<Mutex<Inbox>>,
    cut: u64,
}

impl Open {
    /// Counts a new connection open, with the outage it opened under.
    fn register(inbox: &Arc<Mutex<Inbox>>) -> (Self, Option<Outage>) {
        let (cut, outage) = {
            let mut inbox = inbox.lock().unwrap();
            let cut = inbox.cut;
            inbox.open.push(cut);
            (cut, inbox.outage)
        };

        let open = Self {
            inbox: Arc::clone(inbox),
            cut,
        };

        (open, outage)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut inbox = self.inbox.lock().unwrap();
        if let Some(at) = inbox.open.iter().position(|&open| open == self.cut) {
            inbox.open.remove(at);
        }
    }
}

async fn serve(stream: Stream, inbox: Arc<Mutex<Inbox>>) {
    wait_unless_stalled(&inbox, Stall::Greeting, None).await;
    let (open, outage) = Open::register(&inbox);
    // One accepted just before `fail` would outlive its cut.
    if outage != Some(Outage::Offline) {
        converse(stream, &inbox, open.cut, outage == Some(Outage::Bye)).await;
    }
}

/// Answers the client until it leaves or `fail` drops it, or turns it away
/// at once with a `bye`.
async fn converse(mut stream: Stream, inbox: &Arc<Mutex<Inbox>>, cut: u64, bye: bool) {
    let mut server = Server::new(Options::default(), greeting(bye));
    let mut view = View::default();
    // Only a Folder `SELECT`ed takes a `STORE`.
    let mut opened = Opened {
        folder: INBOX.to_owned(),
        writable: false,
    };

    let mut idling = None;
    let mut authenticating = None;
    loop {
        let next = tokio::select! {
            next = stream.next(&mut server) => next,
            () = tokio::time::sleep(Duration::from_millis(10)) => {
                if !tick(&mut server, &mut view, inbox, cut, idling.is_some().then_some(&*opened.folder)) {
                    return;
                }

                continue;
            }
        };

        let Ok(event) = next else {
            return;
        };

        match event {
            Event::GreetingSent { .. } if bye => return,
            Event::CommandAuthenticateReceived {
                command_authenticate,
            } => authenticating = start_authenticate(&mut server, command_authenticate),
            Event::AuthenticateDataReceived { authenticate_data } => {
                let outage = inbox.lock().unwrap().outage;
                let tag = authenticating.take();
                finish_authenticate(&mut server, tag, &authenticate_data, outage);
            }
            Event::IdleCommandReceived { tag } => {
                let listed = inbox.lock().unwrap().listed.idle;
                idling = start_idle(&mut server, tag, listed);
            }
            Event::IdleDoneReceived => {
                let done = Status::ok(idling.take(), None, "IDLE terminated").unwrap();
                server.enqueue_status(done);
            }
            Event::CommandReceived { command } => {
                if let Some(examined) = examined(&command.body, inbox) {
                    (opened, view) = examined;
                }

                let appending = matches!(command.body, CommandBody::Append { .. });
                if !wait_unless_command_stalled(inbox, &command.body, opened.writable, cut).await
                    || (appending && inbox.lock().unwrap().cut_appends)
                {
                    return;
                }

                answer(&mut server, command, inbox, &opened, &mut view);
            }
            _ => {}
        }
    }
}

/// Accepts `IDLE` where it is `listed`, returning the tag to end it under.
fn start_idle(server: &mut Server, tag: Tag<'static>, listed: bool) -> Option<Tag<'static>> {
    if !listed {
        let refused = Status::bad(Some(tag), None, "IDLE not listed").unwrap();
        server.idle_reject(refused).unwrap();
        return None;
    }

    let accept = CommandContinuationRequest::basic(None, "idling").unwrap();
    server.idle_accept(accept).unwrap();
    Some(tag)
}

/// Answers `command`, telling `view` what a move expunged.
fn answer(
    server: &mut Server,
    command: Command<'static>,
    inbox: &Mutex<Inbox>,
    opened: &Opened,
    view: &mut View,
) {
    let mut inbox = inbox.lock().unwrap();
    if let CommandBody::Login { username, password } = &command.body {
        let status = login(&inbox, command.tag.clone(), username, password.declassify());
        server.enqueue_status(status);
    } else if matches!(command.body, CommandBody::Noop) {
        // A client without IDLE learns what changed from the NOOP's answer.
        if let Some(folder) = inbox.folder(&opened.folder) {
            view.announce(server, folder);
        }

        server.enqueue_status(Status::ok(Some(command.tag), None, "NOOP completed").unwrap());
    } else if matches!(command.body, CommandBody::Append { .. }) {
        let status = appends::append(command, &mut inbox);
        server.enqueue_status(status);
    } else if matches!(
        command.body,
        CommandBody::Move { .. } | CommandBody::Copy { .. } | CommandBody::ExpungeUid { .. }
    ) {
        let status = moves::transfer(server, command, &mut inbox, opened, view);
        server.enqueue_status(status);
    } else {
        if matches!(
            command.body,
            CommandBody::Store { .. } | CommandBody::Search { .. }
        ) && let Some(folder) = inbox.folder(&opened.folder)
        {
            // A UID command may carry what other clients changed (RFC 3501 7.4.1).
            view.announce(server, folder);
        }

        respond(server, command, &mut inbox, opened, view);
    }

    drop(inbox);
}

/// The Folder opened last.
struct Opened {
    folder: String,
    /// `SELECT`ed rather than `EXAMINE`d.
    writable: bool,
}

/// The Folder an `EXAMINE` or a `SELECT` opens, with whether it was a
/// `SELECT`, and what an idling client is told of it.
fn examined(body: &CommandBody<'_>, inbox: &Mutex<Inbox>) -> Option<(Opened, View)> {
    let (CommandBody::Examine { mailbox, .. } | CommandBody::Select { mailbox, .. }) = body else {
        return None;
    };

    let name = mailbox_name(mailbox);
    let view = inbox.lock().unwrap().folder(&name).map(View::of);
    let writable = matches!(body, CommandBody::Select { .. });
    let opened = Opened {
        folder: name,
        writable,
    };

    Some((opened, view.unwrap_or_default()))
}

fn greeting(bye: bool) -> Greeting<'static> {
    let greeting = if bye {
        Greeting::bye(Some(code("UNAVAILABLE")), "Temporary System Error")
    } else {
        Greeting::ok(None, "fake IMAP ready")
    };

    greeting.unwrap()
}

/// Announces what changed to a client idling on `selected`; `false` once the
/// connection opened at `cut` is to be dropped.
fn tick(
    server: &mut Server,
    view: &mut View,
    inbox: &Mutex<Inbox>,
    cut: u64,
    selected: Option<&str>,
) -> bool {
    let mut inbox = inbox.lock().unwrap();
    if inbox.cut != cut {
        return false;
    }

    let folder =
        selected.and_then(|selected| inbox.folders.iter_mut().find(|f| f.name == selected));
    if let Some(folder) = folder {
        view.announce(server, folder);
        for _ in 0..std::mem::take(&mut folder.fleeting) {
            let past = view.len() + 1;
            server.enqueue_data(Data::Exists(past));
            server.enqueue_data(Data::Expunge(NonZeroU32::new(past).unwrap()));
        }
    }

    drop(inbox);
    true
}

fn flags(message: &FakeMessage) -> Vec<FlagFetch<'static>> {
    [
        (message.seen, Flag::Seen),
        (message.answered, Flag::Answered),
        (message.starred, Flag::Flagged),
    ]
    .into_iter()
    .filter(|&(set, _)| set)
    .map(|(_, flag)| FlagFetch::Flag(flag))
    .collect()
}

/// A response code imap-types has no variant for, such as Gmail's.
fn code(atom: &'static str) -> Code<'static> {
    Code::Other(CodeOther::unvalidated(atom.as_bytes()))
}

/// The name a command gives a mailbox, as `LIST` sends it.
fn mailbox_name(mailbox: &Mailbox<'_>) -> String {
    match mailbox {
        Mailbox::Inbox => INBOX.to_owned(),
        Mailbox::Other(other) => String::from_utf8(other.as_ref().to_vec()).unwrap(),
    }
}
