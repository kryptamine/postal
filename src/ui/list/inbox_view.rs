use std::{collections::HashSet, sync::Arc};

use chrono::{DateTime, FixedOffset, Local, Offset, Utc};

use crate::{
    account::config::ContactsChoice,
    cache::{self, Cache},
    domain::body_key::BodyKey,
    domain::folder::{Folder, Role},
    domain::folder_name::FolderName,
    domain::left_out::LeftOut,
    domain::listing::Listing,
    domain::message::Message,
    domain::per_account::{AccountId, PerAccount},
    domain::shown::Shown,
    domain::thread::Key,
    domain::thread_row::ThreadRow,
    domain::uid::Uid,
    render::rendered_previews::PreviewKey,
    render::view::View,
    ui::input::keymap::{Direction, Move},
    ui::input::travel::Travel,
    ui::list::card::Card,
    ui::list::card_windows::Found,
    ui::list::folder_list::FolderList,
    ui::list::list_scroll::ListScroll,
    ui::list::picks::Picks,
    ui::list::search::Search,
};

pub struct InboxView {
    /// The Folder shown; on every run All Inboxes, or the Inbox with one
    /// Account.
    folder: Shown,
    /// Each Account's address.
    accounts: PerAccount<Arc<str>>,
    /// Each Account's Folder and its oldest cached UID, when the server had
    /// nothing older there.
    nothing_below: PerAccount<Option<(FolderName, Uid)>>,
    /// The Account whose cache edge ends the rows, a Backfill of which
    /// shows more: the shown Folder's; in All Inboxes, as ADR 0014 picks;
    /// `None` once the server has nothing older.
    edge: Option<AccountId>,
    /// The shown Folder's rows; `None` until the Cache or the server has some.
    list: Option<FolderList>,
    /// Shows its own rows, from every Folder; `selected` and `scroll` index those.
    search: Option<Search>,
    selected: usize,
    scroll: ListScroll,
    /// The Preview's first row shown; back to 0 whenever the selection
    /// moves to another Message, and kept in range by the Preview widget.
    preview_scroll: usize,
    /// How the Preview shows HTML mail, for every Message.
    html: View,
    picks: Picks,
    /// The Messages shown with their Quote, by Account and body key.
    quoted: HashSet<(AccountId, BodyKey)>,
    /// The local offset as of the last `show`: chrono's `Local` rereads the
    /// time zone every second, and that allocates inside a frame.
    zone: FixedOffset,
    /// How many cards the list showed at most when last drawn.
    screen: usize,
    /// What showed when `take_rows` emptied the rows.
    kept: Option<Kept>,
}

/// What a list keeps in place as its rows are read anew.
#[derive(Default)]
struct Kept {
    /// The Thread and Message selected.
    selected: (Option<Key>, Option<BodyKey>),
    /// The Thread the wheel holds at the top; `None` at the list's own top,
    /// where new mail shows as it comes.
    top: Option<Key>,
}

impl InboxView {
    /// `screen` is how many cards the first frame shows at most.
    pub fn loading(accounts: PerAccount<Arc<str>>, screen: usize) -> Self {
        Self {
            folder: match accounts.first() {
                Some(first) if accounts.len() == 1 => Shown::Folder(Folder::inbox(first)),
                _ => Shown::all_inboxes(),
            },
            nothing_below: accounts.map(|_| None),
            edge: None,
            accounts,
            list: None,
            search: None,
            selected: 0,
            scroll: ListScroll::default(),
            preview_scroll: 0,
            html: View::default(),
            picks: Picks::default(),
            quoted: HashSet::new(),
            zone: Utc.fix(),
            screen,
            kept: None,
        }
    }

    pub const fn folder(&self) -> &Shown {
        &self.folder
    }

    pub const fn accounts(&self) -> &PerAccount<Arc<str>> {
        &self.accounts
    }

    pub const fn search(&self) -> Option<&Search> {
        self.search.as_ref()
    }

    pub const fn searching(&self) -> bool {
        self.search.is_some()
    }

    /// Whether the shown Folder has its rows yet, from the Cache or the server.
    pub const fn loaded(&self) -> bool {
        self.list.is_some()
    }

    /// The Role of the Folder whose rows are shown; `None` in a Search,
    /// whose rows come from every Folder.
    pub fn shown_role(&self) -> Option<Role> {
        self.search.is_none().then(|| self.folder.role()).flatten()
    }

    /// The Role of the Folder the selected Thread is listed from: the
    /// shown one, or in a Search its match's.
    pub fn selected_role(&self) -> Option<Role> {
        let shown = || self.folder.role();
        (self.search.as_ref()).map_or_else(shown, |search| search.role(self.selected))
    }

    /// What `row` counts when it is a Search's last row, under its matches.
    pub fn left_out(&self, row: usize) -> Option<&LeftOut> {
        self.search.as_ref()?.left_out(row)
    }

    pub fn counting(&self) -> bool {
        self.search.as_ref().is_some_and(Search::counting)
    }

    /// Takes that count once it is in, the selection kept on a row.
    pub fn counted(&mut self) {
        if self.search.as_mut().is_some_and(Search::counted) {
            self.selected = self.selected.min(self.rows().saturating_sub(1));
        }
    }

    pub const fn selected(&self) -> usize {
        self.selected
    }

    /// Brings the list's window in range, `highest` telling the highest first
    /// row that shows a card whole.
    pub fn settle_list(&mut self, highest: impl FnOnce(&Self, usize) -> usize) {
        let mut scroll = self.scroll;
        let list = (self.selected, self.rows(), self.screen);
        scroll.settle(list, |whole| highest(self, whole));
        self.scroll = scroll;
    }

    /// Moves the list a card under the wheel, the selection left in place.
    pub const fn wheel(&mut self, direction: Direction) {
        self.scroll.wheel(Travel { direction, rows: 1 });
    }

    /// The list back to the selection, from where the wheel left it.
    pub const fn follow_selection(&mut self) {
        self.scroll.follow_selection();
    }

    pub const fn list_top(&self) -> usize {
        self.scroll.top()
    }

    pub const fn preview_scroll(&self) -> usize {
        self.preview_scroll
    }

    /// The Preview's first row shown, no lower than `last_top`.
    pub fn clamp_preview_scroll(&mut self, last_top: usize) -> usize {
        self.preview_scroll = self.preview_scroll.min(last_top);
        self.preview_scroll
    }

    /// Shows HTML mail in the other View, from the Preview's top.
    pub const fn switch_view(&mut self) {
        self.html = self.html.other();
        self.preview_scroll = 0;
    }

    /// The Account and Folder to ask older Messages of, once the selection or
    /// the wheel is within `near_end` rows of the end; `None` in a Search, of
    /// the Cache alone, or once the server has nothing older.
    pub fn older_page(&self, near_end: usize) -> Option<(AccountId, &FolderName)> {
        let wheeled = self.scroll.wheeled().map(|top| top + self.screen);
        let lowest = wheeled.map_or(self.selected, |bottom| bottom.max(self.selected));
        if self.list.is_none() || self.search.is_some() || lowest + near_end < self.rows() {
            return None;
        }

        // With no edge, every Account has shown all it holds (ADR 0014).
        let account = self.edge?;
        Some((account, self.folder.of(account)?))
    }

    /// A page of older Messages of `folder` of `account` came in; the server
    /// had nothing below `oldest` when it is given.
    pub fn paged(&mut self, account: AccountId, folder: FolderName, oldest: Option<Uid>) {
        self.nothing_below[account] = oldest.map(|uid| (folder, uid));
    }

    pub fn refetched(&mut self, account: AccountId, folder: &FolderName) {
        self.nothing_below[account].take_if(|(at, _)| at == folder);
    }

    /// Suggests for the last word of the Search's Query, if one is under way.
    pub fn suggest(&mut self, caches: &PerAccount<Cache>) -> Result<(), cache::Error> {
        self.search
            .as_mut()
            .map_or_else(|| Ok(()), |search| search.suggest(caches))
    }

    pub const fn picking(&self) -> bool {
        !self.picks.is_empty()
    }

    pub const fn unpick(&mut self) {
        self.picks.clear();
    }

    /// Shows the Folder's Thread `rows`, newest first, and reads the cards
    /// around the selection; `since` and `edge` end the rows (ADR 0014). The
    /// selection stays on the same Thread, or on the same row when it is gone.
    pub fn show(
        &mut self,
        rows: Vec<ThreadRow>,
        (since, edge): (Option<i64>, Option<AccountId>),
        caches: &PerAccount<Cache>,
    ) -> Result<(), cache::Error> {
        self.edge = edge;
        let kept = self.kept.take().unwrap_or_default();
        match &mut self.list {
            Some(list) => list.reset(rows, since),
            None => self.list = Some(FolderList::new(rows, since)),
        }

        if self.search.is_none() {
            self.keep(&kept);
            self.rebase();
            self.fill(caches, self.screen)?;
            self.scroll_back(kept.selected);
        }

        self.zone = Local::now().offset().fix();
        Ok(())
    }

    /// The rows' buffer, emptied, for the Cache to read the rows into anew;
    /// the selection is kept for `show`.
    pub fn take_rows(&mut self) -> Vec<ThreadRow> {
        self.kept = Some(self.kept());
        self.list
            .as_mut()
            .map_or_else(Vec::new, FolderList::take_rows)
    }

    /// Reads the cards around the selection, and around where the wheel holds
    /// the list, unless the windows hold them; the Search's while one is under
    /// way, for a list `screen` cards tall.
    pub fn fill(&mut self, caches: &PerAccount<Cache>, screen: usize) -> Result<(), cache::Error> {
        self.screen = screen;
        let near = self.scroll.near(self.selected, self.rows(), screen);
        if let Some(search) = &mut self.search {
            return search.fill(caches, near);
        }

        match &mut self.list {
            Some(list) => list.fill(caches, &self.folder, near),
            None => Ok(()),
        }
    }

    /// Runs the Search under way, if any, anew over what the Cache holds now.
    pub fn research(&mut self, caches: &PerAccount<Cache>) -> Result<(), cache::Error> {
        let kept = self.kept();
        if let Some(search) = &mut self.search {
            search.run(caches, &self.folder)?;
            self.keep(&kept);
            self.rebase();
            self.fill(caches, self.screen)?;
            self.scroll_back(kept.selected);
        }

        Ok(())
    }

    fn kept(&self) -> Kept {
        let top = self.scroll.wheeled().filter(|&top| top > 0);
        Kept {
            selected: (self.selected_key(), self.selected_body()),
            top: top.and_then(|top| self.key(top)),
        }
    }

    fn keep(&mut self, kept: &Kept) {
        self.keep_row(kept.selected.0);
        if let Some(top) = kept.top.and_then(|key| self.position(key)) {
            self.scroll.keep(top);
        }
    }

    fn keep_row(&mut self, key: Option<Key>) {
        let last = self.rows().saturating_sub(1);
        self.selected = key
            .and_then(|key| self.position(key))
            .unwrap_or_else(|| self.selected.min(last));
    }

    /// The Preview back to its top unless the selection still shows the
    /// Thread and the Message `before` names; a Thread outside the windows,
    /// its cards not read yet, is taken to show the same one.
    fn scroll_back(&mut self, before: (Option<Key>, Option<BodyKey>)) {
        let body = self.selected_body();
        if self.selected_key() != before.0 || body.is_some() && body != before.1 {
            self.preview_scroll = 0;
        }
    }

    /// Moves the selection to `row`, and the list back to it from where the
    /// wheel left it. Rows read anew move it only through `keep`.
    const fn go_to(&mut self, row: usize) {
        self.selected = row;
        self.scroll.follow_selection();
    }

    pub fn select(&mut self, key: Key) {
        let before = (self.selected_key(), self.selected_body());
        self.go_to(self.position(key).unwrap_or(self.selected));
        self.scroll_back(before);
    }

    pub fn select_left_out(&mut self) {
        let last = self.rows().saturating_sub(1);
        if self.left_out(last).is_some() {
            self.go_to(last);
            self.preview_scroll = 0;
        }
    }

    /// Shows `folder` in place of the one shown, without its rows until
    /// `show`: any Search ends, and the newest Message will be selected.
    pub fn switch(&mut self, folder: Shown) {
        self.folder = folder;
        self.picks.clear();
        self.list = None;
        self.search = None;
        self.selected = 0;
        self.scroll = ListScroll::default();
        self.preview_scroll = 0;
    }

    /// Starts a Search over every cached Folder, or resumes the one under
    /// way; false before any rows. Either way, Esc while typing comes back
    /// to the selection now.
    pub fn start_search(
        &mut self,
        caches: &PerAccount<Cache>,
        contacts: ContactsChoice,
    ) -> Result<bool, cache::Error> {
        if self.list.is_none() {
            return Ok(false);
        }

        let (before, body) = (self.selected_key(), self.selected_body());
        if self.search.is_none() {
            self.picks.clear();
            self.search = Some(Search::new(caches, &self.folder, &self.accounts, contacts)?);
            self.scroll = ListScroll::default();
            self.keep_row(before);
            self.fill(caches, self.screen)?;
            self.scroll_back((before, body));
        }

        if let Some(search) = &mut self.search {
            search.before = before;
        }

        Ok(true)
    }

    /// Edits the Query, `edit` saying whether it changed, then runs it
    /// anew and selects the best match.
    pub fn edit_query(
        &mut self,
        caches: &PerAccount<Cache>,
        edit: impl FnOnce(&mut Search) -> bool,
    ) -> Result<(), cache::Error> {
        let selected = self.selected_body();
        let Some(search) = &mut self.search else {
            return Ok(());
        };

        if !edit(search) {
            return Ok(());
        }

        search.run(caches, &self.folder)?;
        self.go_to(0);
        self.rebase();
        self.fill(caches, self.screen)?;
        if self.selected_body() != selected {
            self.preview_scroll = 0;
        }

        Ok(())
    }

    /// Closes the Search's menu; whether it was open.
    pub fn close_menu(&mut self) -> bool {
        self.search.as_mut().is_some_and(Search::close_menu)
    }

    /// Back to the shown Folder's list, on the Thread selected before the
    /// last `/` when `restore` or when the Folder lacks the one selected now,
    /// else on that one.
    pub fn end_search(&mut self, restore: bool) {
        let (selected, body) = (self.selected_key(), self.selected_body());
        let Some(search) = self.search.take() else {
            return;
        };

        self.picks.clear();
        let found = selected
            .filter(|_| !restore)
            .and_then(|key| self.position(key));
        let before = || search.before.and_then(|key| self.position(key));
        self.selected = found.or_else(before).unwrap_or(0);
        self.scroll = ListScroll::default();
        self.scroll_back((selected, body));
    }

    /// Whether the server has nothing older than the `cached` Messages
    /// `cache`, of `account`, holds of `folder`: as the last resync counted
    /// it, or a Backfill found.
    pub fn bottomed(
        &self,
        cache: &Cache,
        account: AccountId,
        (folder, cached): (&FolderName, usize),
    ) -> Result<bool, cache::Error> {
        if cache.whole(folder, cached)? {
            return Ok(true);
        }

        let Some(oldest) = cache.oldest_uid(folder)? else {
            return Ok(true);
        };

        Ok(self.nothing_below[account]
            .as_ref()
            .is_some_and(|(at, uid)| at == folder && *uid == oldest))
    }

    /// What tells the Preview of `message` at `width` from its others.
    pub fn preview_key(&self, message: &Message, width: u16) -> PreviewKey {
        PreviewKey {
            account: message.account,
            body: message.body_key,
            width,
            view: self.html,
            quoted: self.quoted.contains(&(message.account, message.body_key)),
        }
    }

    /// Shows the Quote of the Message `body` of `account`, or hides it.
    pub fn switch_quoted(&mut self, account: AccountId, body: BodyKey) {
        if !self.quoted.remove(&(account, body)) {
            self.quoted.insert((account, body));
        }
    }

    pub fn now(&self) -> DateTime<FixedOffset> {
        Utc::now().with_timezone(&self.zone)
    }

    pub fn apply(&mut self, movement: Move) {
        let last = self.rows().saturating_sub(1);
        let selected = match movement {
            Move::Down => (self.selected + 1).min(last),
            Move::Up => self.selected.saturating_sub(1),
            Move::First => 0,
            Move::Last => last,
        };

        if selected != self.selected {
            self.preview_scroll = 0;
        }

        self.go_to(selected);
    }

    /// Past the last page is fine: the Preview widget clamps it.
    pub const fn scroll(&mut self, travel: Travel) {
        self.preview_scroll = travel.from(self.preview_scroll);
    }

    /// The body key of the selected Thread's newest Message: a UID names
    /// another Message in each Folder.
    pub fn selected_body(&self) -> Option<BodyKey> {
        self.selected_message().map(|m| m.body_key)
    }

    pub fn selected_message(&self) -> Option<&Message> {
        self.row(self.selected)
    }

    /// The Message at `cursor` in the selected Thread's stack, as Reading
    /// has it; without a cursor, the selected one.
    pub fn at_cursor(&self, cursor: Option<BodyKey>) -> Option<&Message> {
        cursor.map_or_else(
            || self.selected_message(),
            |cursor| self.stack().find(|m| m.body_key == cursor),
        )
    }

    /// Whether any of the selected Thread's Messages in its Folder is Unread.
    pub fn selected_unread(&self) -> bool {
        self.found(self.selected).is_some_and(|f| f.thread.unread)
    }

    pub fn selected_key(&self) -> Option<Key> {
        match &self.search {
            Some(search) => search.key(self.selected),
            None => self.list.as_ref()?.key(self.selected),
        }
    }

    /// The selected Thread's Messages, those found in other Folders too:
    /// the oldest, then the rest newest first.
    pub fn stack(&self) -> impl Iterator<Item = &Message> + Clone {
        self.found(self.selected)
            .into_iter()
            .flat_map(|Found { thread, listing }| listing.stack(thread))
    }

    /// How many rows are shown: all, or those a Search narrowed them to.
    pub fn rows(&self) -> usize {
        let all = || self.list.as_ref().map_or(0, FolderList::rows);
        self.search.as_ref().map_or_else(all, Search::rows)
    }

    /// The newest Message of the Thread shown at `row`.
    pub fn row(&self, row: usize) -> Option<&Message> {
        self.found(row)?.newest()
    }

    /// The Messages and Thread of the card at `row`; while searching, with
    /// its matched units and, of a match in Trash or Spam, which of them.
    pub fn card(&mut self, row: usize) -> Option<Card<'_>> {
        if let Some(search) = &mut self.search {
            let aside = (search.role(row)).filter(|r| matches!(r, Role::Trash | Role::Spam));
            let (messages, thread, matched) = search.card(row)?;
            return Some(Card {
                messages,
                thread,
                matched: Some(matched),
                aside,
                folder: None,
            });
        }

        let Found { thread, listing } = self.list.as_ref()?.found(row)?;
        Some(Card {
            messages: listing.messages(),
            thread,
            matched: None,
            aside: None,
            folder: self.folder.folder().map(|folder| &*folder.path),
        })
    }

    fn found(&self, row: usize) -> Option<Found<'_>> {
        match &self.search {
            Some(search) => search.found(row),
            None => self.list.as_ref()?.found(row),
        }
    }

    fn position(&self, key: Key) -> Option<usize> {
        position(self.search.as_ref(), self.list.as_ref(), key)
    }

    /// The Thread at `row`; `None` on the row counting Trash and Spam.
    pub fn key(&self, row: usize) -> Option<Key> {
        match &self.search {
            Some(search) => search.key(row),
            None => self.list.as_ref()?.key(row),
        }
    }

    /// The Picks started again on the rows shown now.
    fn rebase(&mut self) {
        let (search, list) = (self.search.as_ref(), self.list.as_ref());
        self.picks.rebase(|key| position(search, list, key));
    }

    /// Picks from the selected Thread on, or from where the Picks start,
    /// to the Thread `movement` selects.
    pub fn stretch(&mut self, movement: Move) {
        if let Some(key) = self.selected_key() {
            self.picks.start(key, self.selected);
            self.apply(movement);
            // The row counting Trash and Spam is no Thread to pick.
            if self.left_out(self.selected).is_some() {
                self.apply(Move::Up);
            }
        }
    }

    fn picked_keys(&self) -> impl Iterator<Item = Key> + '_ {
        let rows = self.picks.range(self.selected).into_iter().flatten();
        rows.filter_map(|row| self.key(row))
    }

    pub fn picked(&self, row: usize) -> bool {
        let range = self.picks.range(self.selected);
        range.is_some_and(|range| range.contains(&row))
    }

    pub fn count_picked(&self) -> usize {
        self.picks.range(self.selected).map_or(0, Iterator::count)
    }

    /// The picked Threads shown now, read whole from the Cache: those
    /// outside the windows too. `None` with no Picks.
    pub fn picked_listing(
        &mut self,
        caches: &PerAccount<Cache>,
    ) -> Result<Option<Listing>, cache::Error> {
        if self.picks.is_empty() {
            return Ok(None);
        }

        let keys = self.picked_keys().collect();
        let listing = match (&mut self.search, &self.list) {
            (Some(search), _) => search.listing_of(caches, &keys)?,
            (None, Some(list)) => list.listing_of(caches, &self.folder, &keys)?,
            (None, None) => Listing::empty(),
        };

        Ok(Some(listing))
    }

    pub fn picked_accounts(&self) -> HashSet<AccountId> {
        self.picked_keys().map(|key| *key.account()).collect()
    }
}

fn position(search: Option<&Search>, list: Option<&FolderList>, key: Key) -> Option<usize> {
    match search {
        Some(search) => search.find(key),
        None => list?.find(key),
    }
}
