use std::{sync::LazyLock, time::Duration};

use tokio::time::Instant;

use crate::{
    cache::Cache,
    compose::outbox::Outbox,
    domain::indexing::Indexing,
    domain::per_account::{AccountId, PerAccount},
    domain::thread::Key,
    mail::status::Status,
    ui::drafts::awaiting::Awaited,
    ui::exit::Exit,
    ui::highlight::Highlight,
    ui::list::inbox_view::InboxView,
    ui::list::moving::Armed,
    ui::outside::contacts_check::ContactsCheck,
    ui::popup::help::Help,
    ui::popup::layer::Layer,
    ui::popup::over::Over,
    ui::state::dwell::Dwell,
    ui::state::mode::Mode,
    ui::state::showing::Showing,
    ui::state::spinner,
    ui::state::toast::Toast,
    ui::state::undo_stack::UndoStack,
};

/// How long `updated just now` shows once every Account is live. Tests set
/// `POSTAL_FRESH` in seconds: 0 keeps it out of a snapshot taken at any moment.
static FRESH: LazyLock<Duration> = LazyLock::new(|| {
    let set = std::env::var("POSTAL_FRESH").ok();
    let test = set.and_then(|secs| Duration::try_from_secs_f64(secs.parse().ok()?).ok());
    test.unwrap_or(Duration::from_secs(10))
});

/// What the main screen shows over and beside the panes.
#[derive(Default)]
pub struct Screen {
    /// The `?` popup: over everything, `over` included, taking every key
    /// while open.
    pub help: Option<Help>,
    pub toast: Option<Toast>,
    /// Each Account's sync connection's.
    statuses: PerAccount<Status>,
    /// When every Account last came back live from a resync or a connect.
    updated: Option<Instant>,
    /// A page of older Messages under way on the fetch connection.
    pub backfill: Option<Status>,
    /// How far each Account's search index is from every Message.
    pub indexing: PerAccount<Indexing>,
    pub showing: Showing,
    pub over: Over,
    pub highlight: Option<Highlight>,
    pub dwell: Dwell,
    pub undo: UndoStack,
    /// A Delete Forever asked once, until asked again.
    pub erasing: Option<Armed>,
    pub awaited: Awaited,
    /// The Messages in the Outbox not yet accepted.
    outbox: usize,
    /// The read of Contacts started by turning them on, while under way.
    pub contacts_check: ContactsCheck,
}

impl Screen {
    /// `rebuilt` when opening replaced the Cache; `failure` toasts what
    /// failed before it opened.
    pub fn opening(
        rebuilt: bool,
        statuses: PerAccount<Status>,
        failure: Option<&'static str>,
    ) -> Self {
        let toast = failure.map(Toast::error);
        Self {
            indexing: statuses.map(|_| Indexing::default()),
            statuses,
            toast: toast.or_else(|| rebuilt.then(|| Toast::new("cache rebuilt"))),
            ..Self::default()
        }
    }

    /// How far the search index of every Account is from every Message.
    pub fn index_progress(&self) -> Indexing {
        let each = self.indexing.values().copied();
        each.fold(Indexing::default(), Indexing::plus)
    }

    pub fn list(&mut self) {
        self.showing = Showing::List;
    }

    /// The Messages waiting in `outbox`, counted again after it changed.
    pub fn recount(&mut self, outbox: &Outbox) {
        self.outbox = outbox.count();
    }

    pub const fn outbox(&self) -> usize {
        self.outbox
    }

    /// Opens `layer`, else shows the Toast saying why it cannot open.
    pub fn open_or_toast(&mut self, layer: Result<impl Into<Layer>, Toast>) {
        match layer {
            Ok(layer) => self.over.open(layer),
            Err(toast) => self.toast = Some(toast),
        }
    }

    /// Back to the list once the selection left `thread`, the Thread Reading
    /// was opened on; true when it did.
    pub fn follow(&mut self, view: &InboxView, thread: Option<Key>) -> bool {
        let left = self.showing.reading().is_some() && view.selected_key() != thread;
        if left {
            self.list();
        }

        left
    }

    /// What the keys act on, below the `?` popup: the top layer over the
    /// panes, else the panes.
    pub fn keys(&self) -> Mode {
        self.mode_of(self.over.top())
    }

    /// As `keys`, were no popup open: what the hint line is about.
    pub fn keys_under_popups(&self) -> Mode {
        self.mode_of(self.over.under_popups())
    }

    fn mode_of(&self, layer: Option<&Layer>) -> Mode {
        layer
            .and_then(Layer::mode)
            .unwrap_or_else(|| self.showing.mode())
    }

    /// Whether a popup, `?` too, takes the keys.
    pub fn in_popup(&self) -> bool {
        self.help.is_some() || self.over.top().is_some_and(Layer::is_popup)
    }

    pub const fn statuses(&self) -> &PerAccount<Status> {
        &self.statuses
    }

    /// Sets `account`'s Status, and when it leaves every Account live, `now`
    /// as when mail was last updated: a Live always follows another Status.
    pub fn set_status(&mut self, account: AccountId, status: Status, now: Instant) {
        self.statuses[account] = status;
        if self.statuses.values().all(|&s| s == Status::Live) {
            self.updated = Some(now);
        }
    }

    pub fn fresh(&self, now: Instant) -> bool {
        self.fresh_until().is_some_and(|until| now < until)
    }

    /// When `updated just now` goes, while nothing else takes the Status's place.
    fn fresh_until(&self) -> Option<Instant> {
        let live = self.status().0 == Status::Live;
        self.updated.map(|at| at + *FRESH).filter(|_| live)
    }

    /// The worst sync connection's Status, with its Account when there are
    /// several and only the user can act on it; while all are live or only
    /// updating, a Reply's or a Forward's fetch, else the backfill's.
    pub fn status(&self) -> (Status, Option<AccountId>) {
        let worst = self
            .statuses
            .ids()
            .rev()
            .max_by_key(|&i| self.statuses[i].rank());
        let named = worst.filter(|_| self.statuses.len() > 1);
        match (worst.map(|i| self.statuses[i]), self.backfill) {
            (Some(Status::Live | Status::Updating) | None, _) if self.awaited.fetching() => {
                (Status::Fetching, None)
            }
            (Some(Status::Live | Status::Updating) | None, Some(backfill)) => (backfill, None),
            (Some(status), _) => {
                let acted_on = status.warns() || status.needs_sign_in();
                (status, named.filter(|_| acted_on))
            }
            (None, None) => (Status::Live, None),
        }
    }

    /// The first Account only a new sign-in can bring back.
    pub fn to_sign_in(&self) -> Option<AccountId> {
        self.statuses.position(|&s| s.needs_sign_in())
    }

    /// The login flow of `account`, which knows whether its server refused it.
    pub fn sign_in(&self, account: AccountId) -> Exit {
        Exit::SignIn {
            account,
            refused: self.statuses[account] == Status::SignedOut,
        }
    }

    /// A failure is toasted once: the Cache stays in memory after it.
    pub fn notice_write_failure(&mut self, caches: &PerAccount<Cache>) {
        if caches.values().any(Cache::take_write_failure) {
            self.toast = Some(Toast::error("cache write failed"));
        }
    }

    /// When the Toast goes or counts down, the Status's countdown ticks or
    /// its icon turns, `updated just now` goes or the Dwell ends, whichever
    /// is first; `None` while none will.
    pub fn changes_at(&self, now: Instant) -> Option<Instant> {
        let toast = self.toast.as_ref().map(|toast| toast.until);
        let countdown = self.toast.as_ref().and_then(|toast| toast.ticks_at(now));
        let contacts = self.contacts_check.due(now);
        let status = self.status().0;
        let turn = spinner::turns(status).then(|| spinner::next(now));
        [
            toast,
            countdown,
            status.ticks_at(now),
            turn,
            self.fresh_until().filter(|&until| now < until),
            self.dwell.due(),
            contacts,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Shows `toast`, unless a held Send's countdown is up: the only way to
    /// see that `u` still takes it back.
    pub fn toast_unless_held(&mut self, toast: Toast) {
        if !self.toast.as_ref().is_some_and(Toast::is_held) {
            self.toast = Some(toast);
        }
    }

    pub fn expire(&mut self, now: Instant) {
        if self.toast.as_ref().is_some_and(|toast| toast.until <= now) {
            self.toast = None;
        }

        if let Some(toast) = self.contacts_check.finished() {
            self.toast = Some(toast);
        }
    }
}
