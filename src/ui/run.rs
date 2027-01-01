use std::{io, path::Path, time::Duration};

use crossterm::event::Event;
use futures::{FutureExt, Stream, StreamExt, future::FusedFuture};
use ratatui::layout::Rect;
use tokio::time::Instant;

use crate::{
    account::config::{ContactsChoice, NotifyChoice},
    account::release::{install::Binary, restarted::Restarted},
    cache::Cache,
    compose::accounts::Accounts,
    compose::mailto::Mailto,
    compose::outbox::Outbox,
    domain::per_account::{AccountId, PerAccount},
    mail::fetch_requests::FetchRequests,
    mail::held,
    mail::routes::Routes,
    mail::status::Status,
    mail::steering::Ask,
    mail::update::Update,
    ui::alloc_count,
    ui::drafts::awaiting,
    ui::drafts::draft_layer,
    ui::drafts::draft_preview::DraftPreview,
    ui::drafts::drafting,
    ui::drafts::local_list::relist_local,
    ui::error::Error,
    ui::exit::Exit,
    ui::frame::draw,
    ui::frame::layout::{self, Panes},
    ui::frame::theme::Theme,
    ui::input::handle,
    ui::input::keymap,
    ui::list::folder_show::show,
    ui::list::message_list,
    ui::list::older_pages::OlderPages,
    ui::outside::away::Away,
    ui::outside::notifier::Notifier,
    ui::outside::openers::Openers,
    ui::outside::releases::Releases,
    ui::outside::wanted_parts::WantedParts,
    ui::preview::previews::{Previews, Sources},
    ui::react::apply,
    ui::react::mouse::{self, Pressed},
    ui::react::opening::opening,
    ui::react::pointer::Pointer,
    ui::react::take::take,
    ui::react::timed::{expire, next_change},
    ui::scene::Scene,
    ui::state::screen::Screen,
    ui::state::toast::Toast,
    ui::state::ui::Ui,
    ui::terminal::tty::Tty,
    ui::world::World,
};

/// The network work behind the screen and what it reports; what is asked of
/// the fetch and sync connections; and where a Send leaves from.
pub struct Background<'a, W, U> {
    pub work: W,
    /// Each tells the Account it is of.
    pub updates: U,
    pub fetch: FetchRequests,
    pub asks: Routes<Ask>,
    pub accounts: Accounts<'a>,
    pub outbox: &'a Outbox,
    /// Where `config.toml` is, which Settings writes.
    pub config_dir: &'a Path,
    /// Each Account's at the start: signed out until `L` signs it in again.
    pub statuses: PerAccount<Status>,
    /// What failed before the TUI opened again, toasted.
    pub failure: Option<&'static str>,
    /// A `mailto:` link to compose from once the first frame is drawn.
    pub link: Option<Mailto>,
    pub notify: NotifyChoice,
    pub contacts: ContactsChoice,
    pub mouse: bool,
    /// Outlives the session, as a Release found or installed does.
    pub releases: &'a mut Releases,
    /// What the process this one replaced left, after a Release's install.
    pub restarted: Option<Restarted>,
}

/// What the event loop woke to.
enum Woken {
    /// The screen changes on its own: a Toast goes, a Dwell ends.
    Due,
    Leaving,
    Finished,
    Update(Option<(AccountId, Update)>),
    /// A desktop opener exited, with the Toast that says how.
    Opened(Toast),
    Input(Option<io::Result<Event>>),
}

/// The screen, with the terminal, the look, the Previews and the network
/// work it acts on.
pub struct Model<'a> {
    pub tty: Tty<'a>,
    pub theme: &'a mut Theme,
    pub previews: &'a mut Previews,
    pub ui: Ui,
    pub world: World<'a>,
    pub fetch: FetchRequests,
    older: OlderPages,
    pub parts: WantedParts,
    pub openers: Openers,
    pub notifier: Notifier,
    pub away: Away,
    pub pointer: Pointer,
    pub releases: &'a mut Releases,
    /// Until the background work's updates end.
    listening: bool,
}

/// The one event loop: input, and each `Update` from the background work,
/// redrawn after each. The first frame reads only the rows it shows from the
/// Cache, before any network; the rest follows right after it.
pub async fn run(
    mut tty: Tty<'_>,
    theme: &mut Theme,
    caches: &PerAccount<Cache>,
    previews: &mut Previews,
    background: Background<
        '_,
        impl Future<Output = ()>,
        impl Stream<Item = (AccountId, Update)> + Unpin,
    >,
) -> Result<Exit, Error> {
    let (mut updates, asks) = (background.updates, background.asks);
    let world = World {
        caches,
        asks: &asks,
        outbox: background.outbox,
        accounts: background.accounts,
        config_dir: background.config_dir,
        contacts: background.contacts,
    };

    let (statuses, failure) = (background.statuses, background.failure);
    tty.capture_mouse(background.mouse)?;
    let ui = opening(world, &tty, statuses, failure)?;
    let mut model = Model {
        tty,
        theme,
        previews,
        ui,
        world,
        fetch: background.fetch,
        older: OlderPages::default(),
        parts: WantedParts::default(),
        openers: Openers::default(),
        notifier: Notifier::new(background.notify),
        away: Away::new(None),
        pointer: Pointer::default(),
        releases: background.releases,
        listening: true,
    };

    if let Some(restarted) = background.restarted {
        model.restarted(&restarted);
    }

    let mut work = std::pin::pin!(background.work.fuse());
    let _serving = held::Serving::start();
    let mut frame_start = model.first_frame(background.link)?;
    loop {
        if held::should_leave() {
            return Ok(Exit::Moved);
        }

        let text = model.frame()?;
        alloc_count::report(frame_start);
        let change = model.next_change(text);
        let woken = tokio::select! {
            () = tokio::time::sleep_until(change.unwrap_or_else(Instant::now)), if change.is_some() => Woken::Due,
            () = held::woken() => Woken::Leaving,
            () = &mut work, if !work.is_terminated() => Woken::Finished,
            update = updates.next(), if model.listening => Woken::Update(update),
            toast = model.openers.exited() => Woken::Opened(toast),
            event = model.tty.events.next() => Woken::Input(event),
        };

        frame_start = alloc_count::count();
        let step = model.woke(woken, text);

        if let Some(exit) = survive(step, &mut model.ui.screen)? {
            return Ok(exit);
        }

        if let Some(binary) = model.restart() {
            return Ok(Exit::Restart(binary.path().to_owned()));
        }
    }
}

impl Model<'_> {
    /// Does what `woken` brings; the `Exit` when it ends the TUI.
    fn woke(&mut self, woken: Woken, text: Option<Rect>) -> Result<Option<Exit>, Error> {
        let exit = match woken {
            Woken::Due => {
                self.releases.tick(Instant::now());
                let scrolled = mouse::tick(self, Instant::now());
                scrolled.and_then(|()| expire(&mut self.ui, self.world).map(|()| None))
            }
            Woken::Leaving | Woken::Finished => Ok(None),
            Woken::Update(None) => {
                self.listening = false;
                Ok(None)
            }
            Woken::Update(Some((account, update))) => self.arrive(account, update).map(|()| None),
            Woken::Opened(toast) => {
                self.ui.screen.toast_unless_held(toast);
                Ok(None)
            }
            Woken::Input(event) => self.input(event, text),
        };

        let screen = &mut self.ui.screen;
        if !screen.toast.as_ref().is_some_and(Toast::is_held) {
            screen.toast = self.releases.toast().or_else(|| screen.toast.take());
        }

        // Every key ends hint mode, so its labels go stale only by what
        // else changed the panes; one check after each wake covers it all.
        let Ui { view, screen } = &mut self.ui;
        screen.over.drop_unshown(view, &screen.showing);
        self.drop_unshown_highlight()?;
        exit
    }

    /// Mail that came or went may have put another mail in the pane.
    fn drop_unshown_highlight(&mut self) -> Result<(), Error> {
        if let Some(highlight) = &self.ui.screen.highlight {
            let panes = self.panes()?;
            if !self.scene(&panes).showing(&highlight.on) {
                self.drop_highlight();
            }
        }

        Ok(())
    }

    /// Ends the Highlight, and the drag or the click under way.
    fn drop_highlight(&mut self) {
        self.ui.screen.highlight = None;
        self.pointer.forget();
    }

    pub fn panes(&self) -> Result<Panes, Error> {
        self.tty.panes(self.ui.screen.showing.mode())
    }

    pub const fn scene<'a>(&'a self, panes: &'a Panes) -> Scene<'a> {
        Scene {
            theme: self.theme,
            accounts: self.world.accounts,
            view: &self.ui.view,
            screen: &self.ui.screen,
            previews: self.previews,
            panes,
        }
    }

    /// Says the Release this process runs was just installed, and takes on
    /// the focus the process before it knew.
    fn restarted(&mut self, restarted: &Restarted) {
        let toast = Toast::until_key(format!("Postal {} installed", restarted.version));
        self.ui.screen.toast = Some(toast);
        self.notifier
            .installed(&restarted.version, restarted.focused);
        self.away = Away::new(restarted.focused);
    }

    /// Draws the first frame from the rows it read, reads the rest of the
    /// list, then composes `link`'s Draft. A frame's allocations count from
    /// what triggered it to the end of its draw; the next counts from here.
    fn first_frame(&mut self, link: Option<Mailto>) -> Result<u64, Error> {
        let start = alloc_count::count();
        self.draw()?;
        alloc_count::report(start);
        let start = alloc_count::count();
        show(&mut self.ui.view, self.world.caches, None)?;
        if let Some(link) = link {
            drafting::compose_link(&link, &mut self.tty, &mut self.ui, self.world)?;
        }

        Ok(start)
    }

    /// Reads the cards around the selection, readies the Previews and older
    /// pages the screen wants, then draws it; returns where the Preview's
    /// text goes.
    fn frame(&mut self) -> Result<Option<Rect>, Error> {
        let panes = self.panes()?;
        if let Some(list) = panes.list {
            let screen = message_list::capacity(list.height);
            self.ui.view.fill(self.world.caches, screen)?;
        }

        let text = panes.preview.map(layout::text_area);
        if let Some(text) = text {
            let sources = Sources {
                caches: self.world.caches,
                fetch: &self.fetch,
            };
            let reading = self.ui.screen.showing.reading();
            self.previews
                .want(sources, &self.ui.view, reading, text.width)?;
        }

        if let Some(preview) = self.ui.screen.over.get_mut::<DraftPreview>() {
            let (accounts, look) = (self.world.accounts, self.theme.mail_look());
            draft_layer::lay_out(preview, accounts, panes.body, self.previews, look);
        }

        self.older
            .want(&self.ui.view, self.world.caches, &self.fetch);
        self.draw()?;
        Ok(text)
    }

    fn draw(&mut self) -> Result<(), Error> {
        self.ui.screen.notice_write_failure(self.world.caches);
        self.read_label_hues()?;
        let accounts = self.world.accounts;
        draw::draw(
            self.tty.terminal,
            self.theme,
            accounts,
            &mut self.ui,
            self.previews,
        )?;
        Ok(())
    }

    fn read_label_hues(&mut self) -> Result<(), Error> {
        let caches = self.world.caches;
        // One flag for every Account, which share the Cache.
        if caches.values().next().is_some_and(Cache::take_new_hues) {
            let hues: Result<_, _> = caches.values().map(Cache::label_hues).collect();
            self.theme.label_hues = hues?;
        }

        Ok(())
    }

    fn arrive(&mut self, account: AccountId, update: Update) -> Result<(), Error> {
        self.fetch.notice(account, &update);
        let screen = &mut self.ui.screen;
        let awaited = screen.awaited.notice(account, &update);
        if let Some(toast) = self.parts.notice(account, &update, &self.openers) {
            screen.toast = Some(toast);
        }

        self.older.notice(&update);
        if let Update::Arrived(arrivals) = &update {
            self.notifier.arrived(arrivals, self.away.focused());
        }

        apply::apply(account, update, &mut self.ui, self.world, self.previews)?;
        awaiting::finish(awaited, &mut self.tty, &mut self.ui.screen, self.world)
    }

    /// Takes one input event; the `Exit` when it ends the TUI.
    fn input(
        &mut self,
        event: Option<io::Result<Event>>,
        text: Option<Rect>,
    ) -> Result<Option<Exit>, Error> {
        // A Draft opened, closed, discarded or brought back changes the list.
        let drafts = |screen: &Screen| (screen.over.is_open::<DraftPreview>(), screen.undo.count());
        let before = drafts(&self.ui.screen);
        let now = Instant::now();
        match &event {
            Some(Ok(Event::FocusGained)) => self.away.focus(true, now),
            Some(Ok(Event::FocusLost)) => self.away.focus(false, now),
            // The rows wrap to another width.
            Some(Ok(Event::Resize(..))) => self.drop_highlight(),
            Some(Ok(Event::Key(key))) => {
                self.away.key(now);
                if keymap::pressed(*key) {
                    self.drop_highlight();
                }

                let screen = &mut self.ui.screen;
                if screen.toast.as_ref().is_some_and(|toast| toast.until_key) {
                    screen.toast = None;
                }
            }
            _ => {}
        }

        let exit = if let Some(Ok(Event::Mouse(event))) = event {
            mouse::act(self, event, now)?
        } else {
            let step = handle::handle(event, &mut self.ui, half_page(text))?;
            take(self, step, text)?
        };

        if exit.is_none() && before != drafts(&self.ui.screen) {
            relist_local(&mut self.ui.screen, self.world.outbox);
        }

        Ok(exit)
    }
}

impl Model<'_> {
    /// When the screen next changes on its own, or a Release's work is due,
    /// or a Release waiting for a restart looks again at whether it may.
    fn next_change(&mut self, text: Option<Rect>) -> Option<Instant> {
        let now = Instant::now();
        let screen = next_change(&mut self.ui, self.previews, text);
        let away = self.away.from().filter(|_| self.releases.waits());
        // Once away, what blocked the restart may end without waking the loop.
        let away = away.map(|at| at.max(now + Duration::from_secs(1)));
        let scrolls = self.pointer.pressed.as_ref().and_then(Pressed::due);
        [screen, self.releases.due(now), away, scrolls]
            .into_iter()
            .flatten()
            .min()
    }

    /// The binary to restart as, when a Release waits and nothing is lost
    /// by it: no countdown, and once away, an empty Outbox, no first sync
    /// or Backfill, nothing open but the panes.
    fn restart(&self) -> Option<&Binary> {
        let Ui { view, screen } = &self.ui;
        let counted = !screen.toast.as_ref().is_some_and(Toast::is_held);
        let syncing = screen.backfill.is_some()
            || screen
                .statuses()
                .values()
                .any(|s| matches!(s, Status::Syncing { .. }));
        let open = screen.over.top().is_some() || screen.help.is_some() || view.searching();
        let away = self.away.from().is_some_and(|at| at <= Instant::now());
        let idle = away && screen.outbox() == 0 && !open && !syncing;
        self.releases.restart(counted, idle, self.away.focused())
    }
}

/// Rows a half-page scroll moves the Preview `text` by.
fn half_page(text: Option<Rect>) -> usize {
    text.map_or(1, |t| usize::from(t.height / 2).max(1))
}

/// A Cache error in answer to one event is toasted and the session goes
/// on. One in the frame ends it, as it would recur on every frame.
fn survive(step: Result<Option<Exit>, Error>, screen: &mut Screen) -> Result<Option<Exit>, Error> {
    match step {
        Err(Error::Cache(error)) => {
            tracing::error!("{error}");
            screen.toast = Some(Toast::error("cache error"));
            Ok(None)
        }
        step => step,
    }
}
