use std::collections::{HashMap, HashSet};

use futures::channel::mpsc::UnboundedSender;

use crate::{
    account::config::Config,
    cache::{self, Cache},
    domain::address::Address,
    domain::folder_name,
    domain::folder_name::FolderName,
    domain::message::Message,
    domain::per_account::{AccountId, PerAccount},
    domain::uid::Uid,
    mail::body_fetch::{BodyRequest, Fetched, Standing},
    mail::fetch_requests::FetchRequests,
    mail::update::{FetchLink, Update},
    render::body::Body,
    render::html_job::HtmlJob,
    render::mail_look::MailLook,
    render::preview::Preview,
    render::preview_render::Job,
    render::rendered_previews::{PreviewKey, RenderedPreviews},
    ui::list::inbox_view::InboxView,
    ui::preview::reading::Reading,
    ui::preview::render_queue::RenderQueue,
};

/// Rows on each side of the selection whose Preview is made ready too.
const NEIGHBOURS: usize = 2;

const CONNECTING: &str = "Connecting…";
const RECONNECTING: &str = "Not downloaded yet · reconnecting…";
const SIGNED_OUT: &str = "Not downloaded yet · signed out";

/// Where a Preview's body comes from: the Cache, else the fetch connection.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub caches: &'a PerAccount<Cache>,
    pub fetch: &'a FetchRequests,
}

/// Gets Previews ready: fetches bodies the Cache lacks, renders on a thread
/// of its own, and keeps what it rendered. Its UIDs are those of `folder`
/// of `account`, which is `None` until a Folder is asked of.
pub struct Previews {
    account: Option<AccountId>,
    folder: FolderName,
    rendered: RenderedPreviews,
    rendering: HashSet<PreviewKey>,
    /// UIDs of the latest request not yet answered: the server serves only
    /// that one. One it does not answer for stays here.
    fetching: HashSet<Uid>,
    /// The selection of the latest request.
    asked: Option<Uid>,
    /// The fetch link of `account`, as last wanted.
    link: Option<FetchLink>,
    /// UIDs found without a body while the link is not live.
    waiting: HashSet<Uid>,
    /// The placeholder of each body the server refused, until a reconnect.
    refused: HashMap<Uid, String>,
    /// Each Account's address, for the invitations its Previews show.
    emails: PerAccount<Address>,
    look: MailLook,
    queue: RenderQueue,
}

impl Previews {
    /// Starts the render thread, which sends each Preview back to `updates`.
    pub fn start(
        accounts: &PerAccount<Config>,
        updates: UnboundedSender<(AccountId, Update)>,
        look: MailLook,
    ) -> Self {
        Self {
            account: None,
            folder: folder_name::INBOX.into(),
            rendered: RenderedPreviews::default(),
            rendering: HashSet::new(),
            fetching: HashSet::new(),
            asked: None,
            link: None,
            waiting: HashSet::new(),
            refused: HashMap::new(),
            emails: accounts.map(|config| config.email.clone()),
            look,
            queue: RenderQueue::start(updates),
        }
    }

    /// Renders every Preview again in `look`: the ends of buttons change
    /// with the font.
    pub fn set_look(&mut self, look: MailLook) {
        self.look = look;
        self.rendered = RenderedPreviews::default();
    }

    /// The selected Message's Preview at `width`, once rendered.
    pub fn get(&self, view: &InboxView, width: u16) -> Option<&Preview> {
        self.rendered
            .get(view.preview_key(view.selected_message()?, width))
    }

    pub fn body(&self, view: &InboxView, message: &Message, width: u16) -> Body<'_> {
        if let Some(preview) = self.rendered.get(view.preview_key(message, width)) {
            return Body::Rendered(preview);
        }

        // What is known by UID is of `folder` alone.
        if !self.holds(message) {
            return Body::Loading;
        }

        if let Some(why) = self.refused.get(&message.uid) {
            return Body::Unavailable(why);
        }

        if !self.waiting.contains(&message.uid) {
            return Body::Loading;
        }

        match self.link {
            Some(FetchLink::Starting) => Body::Unavailable(CONNECTING),
            Some(FetchLink::Reconnecting) => Body::Unavailable(RECONNECTING),
            Some(FetchLink::Down) => Body::Unavailable(SIGNED_OUT),
            Some(FetchLink::Live) | None => Body::Loading,
        }
    }

    /// Where the selected Message's Preview stands; `Loading` with none.
    pub fn selected(&self, view: &InboxView, width: u16) -> Body<'_> {
        view.selected_message()
            .map_or(Body::Loading, |message| self.body(view, message, width))
    }

    /// Readies the Previews of the Messages `reading` unfolds, or else of the
    /// selection and its neighbours, at `width`.
    pub fn want(
        &mut self,
        sources: Sources<'_>,
        view: &InboxView,
        reading: Option<&Reading>,
        width: u16,
    ) -> Result<(), cache::Error> {
        match reading {
            Some(reading) => self.want_stack(sources, view, reading, width),
            None => self.want_around(sources, view, width),
        }
    }

    /// When all are rendered already this does not allocate.
    fn want_around(
        &mut self,
        sources: Sources<'_>,
        view: &InboxView,
        width: u16,
    ) -> Result<(), cache::Error> {
        let selected = view.selected();
        let around = selected.saturating_sub(NEIGHBOURS)..=selected + NEIGHBOURS;
        // The selection first, so the queue hears it is preferred before the
        // jobs of its neighbours.
        let rows = std::iter::once(selected).chain(around.filter(|&i| i != selected));
        let wanted = rows.filter_map(|index| Some((view.row(index)?, index == selected)));
        let folder = view
            .selected_message()
            .and_then(|m| Some((m.account, m.folder.as_ref()?)));
        let key = |m: &Message| view.preview_key(m, width);
        self.ready(sources, folder.or_else(|| shown(view)), wanted, key)?;
        Ok(())
    }

    /// The one at the cursor is asked for first.
    fn want_stack(
        &mut self,
        sources: Sources<'_>,
        view: &InboxView,
        reading: &Reading,
        width: u16,
    ) -> Result<(), cache::Error> {
        let cursor = reading.cursor;
        let stack = view.stack().filter(|m| reading.unfolded(m.body_key));
        let wanted = stack.clone().map(|m| (m, m.body_key == cursor));
        let at_cursor = stack
            .filter(|m| m.body_key == cursor)
            .find_map(|m| Some((m.account, m.folder.as_ref()?)));
        let key = |m: &Message| view.preview_key(m, width);
        self.ready(sources, at_cursor.or_else(|| shown(view)), wanted, key)
    }

    /// Renders each `(message, selected)` whose body is cached under its `key`
    /// and asks the server in `folder`, if any, for the rest of that Folder's.
    /// When all are rendered already this does not allocate.
    fn ready<'m>(
        &mut self,
        sources: Sources<'_>,
        folder: Option<(AccountId, &FolderName)>,
        wanted: impl Iterator<Item = (&'m Message, bool)>,
        key: impl Fn(&Message) -> PreviewKey,
    ) -> Result<(), cache::Error> {
        if let Some((account, folder)) = folder
            && (self.account != Some(account) || self.folder != *folder)
        {
            self.switch(account, folder);
        }

        self.link = self.account.map(|account| sources.fetch.link(account));

        let mut request = BodyRequest {
            folder: self.folder.clone(),
            selected: None,
            neighbours: Vec::new(),
        };

        for (message, selected) in wanted {
            let key = key(message);
            let here = folder.is_some() && self.holds(message);
            // A rendered Preview leaves the queue alone: each order sent may
            // allocate a block of the channel, in a frame that must not.
            if self.rendered.touch(key) {
                continue;
            }

            if selected {
                self.queue.prefer(key);
            }

            if self.rendering.contains(&key) || (here && self.unavailable(message.uid)) {
                continue;
            }

            // A body on its way is not in the Cache yet.
            let body = if here && self.fetching.contains(&message.uid) {
                None
            } else {
                sources.caches[message.account].body(message.body_key)?
            };

            match body {
                Some(body) => self.render(key, body),
                // It came with the Thread, or comes once its Folder is asked.
                None if !here => {}
                None if self.link == Some(FetchLink::Live) => {
                    if selected {
                        request.selected = Some(message.uid);
                    } else {
                        request.neighbours.push(message.uid);
                    }
                }
                // `here` needs an Account, so its link is known, and not live.
                None => {
                    self.waiting.insert(message.uid);
                }
            }
        }

        self.ask(request, sources.fetch);
        Ok(())
    }

    /// Forgets what it knew by UID: `folder` has others. Rendered
    /// Previews are kept by body, shared across Folders.
    fn switch(&mut self, account: AccountId, folder: &FolderName) {
        self.account = Some(account);
        self.folder = folder.clone();
        self.fetching.clear();
        self.asked = None;
        self.waiting.clear();
        self.refused.clear();
    }

    /// Whether `message`'s UID is one of `folder`'s.
    fn holds(&self, message: &Message) -> bool {
        self.account == Some(message.account) && message.folder.as_ref() == Some(&self.folder)
    }

    /// Whether the body of `uid` cannot come for now.
    fn unavailable(&self, uid: Uid) -> bool {
        self.waiting.contains(&uid) || self.refused.contains_key(&uid)
    }

    /// Sends `request` unless the latest one covers it, selection included.
    fn ask(&mut self, mut request: BodyRequest, fetch: &FetchRequests) {
        let covered = request.selected.is_none_or(|uid| self.asked == Some(uid))
            && request
                .neighbours
                .iter()
                .all(|uid| self.fetching.contains(uid));
        if covered {
            return;
        }

        request.neighbours.sort_unstable();
        self.asked = request.selected;
        self.fetching.clear();
        self.fetching
            .extend(request.selected.iter().chain(&request.neighbours));
        if let Some(account) = self.account {
            fetch.send(account, Standing::Bodies(request));
        }
    }

    fn render(&mut self, key: PreviewKey, body: Vec<u8>) {
        self.rendering.insert(key);
        let job = Job {
            key,
            body,
            look: self.look,
            own: self.emails[key.account].clone(),
        };

        self.queue.render(job);
    }

    /// Lays `job` out on the render thread; `account` names the Update it
    /// comes back as.
    pub fn lay_out(&self, account: AccountId, job: HtmlJob) {
        self.queue.lay_out(account, job);
    }

    /// Bodies fetched in `folder`; those of a Folder no longer shown are
    /// in the Cache, and no UID here waits on them.
    pub fn fetched(&mut self, account: AccountId, folder: &FolderName, fetched: Fetched) {
        if self.account != Some(account) || self.folder != *folder {
            return;
        }

        match fetched {
            Fetched::Stored(uids) => {
                for uid in uids {
                    self.fetching.remove(&uid);
                    self.waiting.remove(&uid);
                }
            }
            Fetched::Refused { uids, reason } => {
                for uid in uids {
                    self.fetching.remove(&uid);
                    self.refused.insert(uid, format!("Couldn't load: {reason}"));
                }
            }
        }
    }

    /// `folder` has other UIDs now: what was known by the old ones goes.
    pub fn refetched(&mut self, account: AccountId, folder: &FolderName) {
        if self.account == Some(account) && self.folder == *folder {
            self.switch(account, folder);
        }
    }

    /// Back up, every body that could not come is asked for again as it is
    /// wanted.
    pub fn link(&mut self, account: AccountId, link: FetchLink) {
        if Some(account) == self.account && link == FetchLink::Live {
            self.waiting.clear();
            self.refused.clear();
        }
    }

    pub fn rendered(&mut self, key: PreviewKey, preview: Preview) {
        self.rendering.remove(&key);
        self.rendered.insert(key, preview);
    }
}

/// The Folder the list shows, none in All Inboxes.
fn shown(view: &InboxView) -> Option<(AccountId, &FolderName)> {
    view.folder().folder().map(|f| (f.account, &f.name))
}
