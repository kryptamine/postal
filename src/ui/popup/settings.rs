use std::{
    error::Error,
    path::{Path, PathBuf},
    time::Duration,
};

use crossterm::event::KeyEvent;

use crate::{
    account::config::{
        self, AvatarChoice, ComposeFormat, ContactsChoice, IconChoice, NotifyChoice, SecretStore,
        Terminal, UpdateChoice,
    },
    account::config_file::ConfigFile,
    account::mailto_handler::{self, CHOOSES_TERMINAL},
    account::partial_config::PartialConfig,
    account::provider::Provider,
    account::secret_key,
    domain::address::Address,
    ui::exit::Exit,
    ui::input::field::{self, Change, Stroke},
    ui::input::step::{Live, Step},
    ui::input::travel::Travel,
    ui::list::list_scroll::ListScroll,
    ui::popup::layer_act::Act,
    ui::popup::settings_keys::{KEYS, SettingsKey},
    ui::popup::settings_mode::{Field, Mode},
    ui::popup::settings_section::Section,
    ui::popup::settings_value::Value,
    ui::state::mode,
};

/// One row of a Settings tab the selection can rest on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// The Account at this place in `config.toml`.
    Account(usize),
    /// The signature of the Account at this place.
    Signature(usize),
    Add,
    Choice(Value),
    Name,
    SendDelay,
    /// Whether mailto: links open in Postal.
    Handler,
    Avatars,
    Mouse,
    /// The program a mailto: link runs in place of a terminal.
    TerminalCommand,
}

/// How a written change reaches the running TUI.
enum Effect {
    Live(Live),
    /// Read at start, so closing Settings reloads the session.
    Reload,
    /// Written, and read anew wherever it is used.
    Saved,
}

/// The settings of `config.toml`, each change written at once.
pub struct Settings {
    dir: PathBuf,
    pub accounts: Vec<(Address, Provider)>,
    /// The first line of each Account's signature, where it reads.
    pub signatures: Vec<Option<String>>,
    pub icons: IconChoice,
    pub avatars: AvatarChoice,
    pub mouse: bool,
    pub notify: NotifyChoice,
    pub name: Option<String>,
    pub send_delay: Duration,
    pub secrets: SecretStore,
    pub terminal: Terminal,
    pub contacts: ContactsChoice,
    pub compose_format: ComposeFormat,
    pub update: UpdateChoice,
    /// The Update tab's heading: the running version, and the one found.
    pub release: String,
    /// Whether the system hands mailto: links to Postal.
    pub handler: bool,
    section: Section,
    /// Index into the tab's rows.
    selected: usize,
    scroll: ListScroll,
    mode: Mode,
    /// Why the last change was not made.
    pub failure: Option<String>,
    reload: bool,
}

impl Settings {
    /// Settings as `config.toml` in `dir` has them now.
    pub fn open(dir: &Path, release: String) -> Result<Self, config::Error> {
        let config = PartialConfig::load(&dir.join("config.toml"))?;
        Ok(Self {
            dir: dir.to_owned(),
            signatures: signatures(&config),
            accounts: config
                .accounts()
                .map(|(email, provider)| (email.clone(), provider))
                .collect(),
            icons: config.icons,
            avatars: config.avatars,
            mouse: config.mouse,
            notify: config.notify,
            name: config.name,
            send_delay: config.send_delay,
            secrets: config.secrets,
            terminal: config.terminal,
            contacts: config.contacts,
            compose_format: config.compose_format,
            update: config.update,
            release,
            handler: mailto_handler::is_set_up(),
            section: Section::Accounts,
            selected: 0,
            scroll: ListScroll::default(),
            mode: Mode::Browsing,
            failure: None,
            reload: false,
        })
    }

    pub const fn mode(&self) -> &Mode {
        &self.mode
    }

    pub const fn section(&self) -> Section {
        self.section
    }

    pub fn rows(&self) -> impl Iterator<Item = Row> {
        self.rows_of(self.section)
    }

    /// The rows of `section`: its Accounts, or its values.
    pub fn rows_of(&self, section: Section) -> impl Iterator<Item = Row> {
        let first = (section == Section::Mailto).then_some(Row::Handler);
        let accounts = (section == Section::Accounts)
            .then_some(0..self.accounts.len())
            .into_iter()
            .flatten()
            .flat_map(|account| [Row::Account(account), Row::Signature(account)]);
        let values = Value::of(section).iter().copied().map(Row::Choice);
        let last = match section {
            Section::Accounts => Some(Row::Add),
            Section::Icons => Some(Row::Avatars),
            Section::Name => Some(Row::Name),
            Section::Send => Some(Row::SendDelay),
            Section::Mouse => Some(Row::Mouse),
            Section::Mailto if CHOOSES_TERMINAL => Some(Row::TerminalCommand),
            Section::Notify
            | Section::Secrets
            | Section::Mailto
            | Section::Contacts
            | Section::Update => None,
        };
        first.into_iter().chain(accounts).chain(values).chain(last)
    }

    pub fn selected(&self) -> Row {
        self.rows().nth(self.selected).unwrap_or(Row::Add)
    }

    pub fn in_effect(&self, value: Value) -> bool {
        match value {
            Value::Icons(icons) => icons == self.icons,
            Value::Notify(notify) => notify == self.notify,
            Value::Secrets(store) => store == self.secrets,
            Value::Terminal(app) => self.terminal == Terminal::App(app),
            Value::Contacts(contacts) => contacts == self.contacts,
            Value::Compose(format) => format == self.compose_format,
            Value::Update(update) => update == self.update,
        }
    }

    const fn go_to(&mut self, row: usize) {
        self.selected = row;
        self.scroll.follow_selection();
    }

    /// Brings the window, `fitting` rows tall, in range of the rows.
    pub fn settle(&mut self, fitting: usize) {
        let list = (self.selected, self.rows().count(), fitting);
        self.scroll.settle_lines(list);
    }

    /// The first row shown.
    pub const fn top(&self) -> usize {
        self.scroll.top()
    }

    /// Shows the tab `section`, its value in effect selected.
    fn switch(&mut self, section: Section) {
        self.section = section;
        let in_effect = |row| matches!(row, Row::Choice(value) if self.in_effect(value));
        let at = self.rows().position(in_effect);
        self.selected = at.unwrap_or(0);
        self.scroll = ListScroll::default();
        self.failure = None;
    }

    pub fn key(&mut self, key: KeyEvent) -> Act {
        match std::mem::replace(&mut self.mode, Mode::Browsing) {
            Mode::Browsing => {}
            Mode::Typing(typing, typed) => return self.type_into(typing, typed, key),
            Mode::Unlinking(email) => {
                return match field::stroke(key) {
                    Some(Stroke::Change(Change::Type('y' | 'Y'))) => {
                        Act::Step(Step::Exit(Exit::Unlink(email)))
                    }
                    Some(Stroke::Cancel) => Act::Step(Step::Exit(Exit::Quit)),
                    _ => Act::Stay,
                };
            }
        }

        let last = self.rows().count().saturating_sub(1);
        match KEYS.action(key, mode::Mode::Settings) {
            Some(SettingsKey::NextTab) => self.switch(self.section.next(true)),
            Some(SettingsKey::PreviousTab) => self.switch(self.section.next(false)),
            Some(SettingsKey::Down) => self.go_to((self.selected + 1).min(last)),
            Some(SettingsKey::Up) => self.go_to(self.selected.saturating_sub(1)),
            Some(SettingsKey::Unlink) => {
                if let Row::Account(account) = self.selected() {
                    self.failure = None;
                    self.mode = Mode::Unlinking(self.accounts[account].0.clone());
                }
            }
            Some(SettingsKey::SignIn) => {
                if let Row::Account(account) = self.selected() {
                    return Act::Step(Step::SignIn(self.accounts[account].0.clone()));
                }
            }
            Some(SettingsKey::Change) => return self.act(),
            Some(SettingsKey::Close) => return self.close(),
            None => return Act::shared(key, mode::Mode::Settings),
        }

        Act::Stay
    }

    pub const fn close(&self) -> Act {
        Act::Close(if self.reload {
            Step::Exit(Exit::Reload)
        } else {
            Step::Stay
        })
    }

    pub const fn wheel(&mut self, travel: Travel) {
        self.scroll.wheel(travel);
    }

    /// Whether a click is spent on the question before an unlink, which it
    /// answers as any key but `y` does.
    fn keep_account(&mut self) -> bool {
        let asked = matches!(self.mode, Mode::Unlinking(_));
        if asked {
            self.mode = Mode::Browsing;
        }

        asked
    }

    pub fn click_tab(&mut self, section: Section) -> Act {
        if !self.keep_account() && section != self.section {
            self.mode = Mode::Browsing;
            self.switch(section);
        }

        Act::Stay
    }

    /// Does what `Enter` does on `row`, unless it is typed into already.
    pub fn click_row(&mut self, row: Row) -> Act {
        let typed = matches!(self.mode, Mode::Typing(..)) && row == self.selected();
        if self.keep_account() || typed {
            return Act::Stay;
        }

        let Some(at) = self.rows().position(|listed| listed == row) else {
            return Act::Stay;
        };

        self.mode = Mode::Browsing;
        self.go_to(at);
        self.act()
    }

    /// A key while `typing` is edited: Enter saves it, Esc leaves it as it was.
    fn type_into(&mut self, typing: Field, mut typed: String, key: KeyEvent) -> Act {
        match field::stroke(key) {
            Some(Stroke::Submit) => {
                let text = Some(typed.trim().to_owned()).filter(|text| !text.is_empty());
                return match typing {
                    Field::Name => self.apply(|settings| settings.rename(text)),
                    Field::SendDelay => {
                        self.apply(|settings| settings.set_send_delay(text.as_deref()))
                    }
                    Field::TerminalCommand => {
                        let terminal = text.map_or_else(Terminal::default, Terminal::Command);
                        self.apply(|settings| settings.set_terminal(terminal))
                    }
                };
            }
            Some(Stroke::Back) => {}
            Some(Stroke::Cancel) => return Act::Step(Step::Exit(Exit::Quit)),
            stroke => {
                if let Some(Stroke::Change(change)) = stroke {
                    change.apply(&mut typed);
                }

                self.mode = Mode::Typing(typing, typed);
            }
        }

        Act::Stay
    }

    fn act(&mut self) -> Act {
        match self.selected() {
            Row::Account(_) => {}
            Row::Signature(account) => {
                if let Some((email, _)) = self.accounts.get(account) {
                    self.failure = None;
                    return Act::Step(Step::Signature(email.clone()));
                }
            }
            Row::Add => return Act::Step(Step::Exit(Exit::AddAccount)),
            Row::Name => {
                self.mode = Mode::Typing(Field::Name, self.name.clone().unwrap_or_default());
            }
            Row::SendDelay => {
                let seconds = self.send_delay.as_secs().to_string();
                self.mode = Mode::Typing(Field::SendDelay, seconds);
            }
            Row::TerminalCommand => {
                let command = match &self.terminal {
                    Terminal::Command(command) => command.clone(),
                    Terminal::App(_) => String::new(),
                };

                self.mode = Mode::Typing(Field::TerminalCommand, command);
            }
            Row::Handler => return self.apply(Self::switch_handler),
            Row::Avatars => return self.apply(Self::switch_avatars),
            Row::Mouse => return self.apply(Self::switch_mouse),
            Row::Choice(value) => return self.choose(value),
        }

        Act::Stay
    }

    /// Puts `value` in effect, unless it is already.
    fn choose(&mut self, value: Value) -> Act {
        if self.in_effect(value) {
            return Act::Stay;
        }

        self.apply(|settings| match value {
            Value::Icons(icons) => {
                settings.write(|config| config.set_icons(icons))?;
                settings.icons = icons;
                Ok(Effect::Live(Live::Icons(icons)))
            }
            Value::Notify(notify) => {
                settings.write(|config| config.set_notify(notify))?;
                settings.notify = notify;
                Ok(Effect::Live(Live::Notify(notify)))
            }
            Value::Secrets(store) => settings.switch_store(store),
            Value::Terminal(app) => settings.set_terminal(Terminal::App(app)),
            Value::Compose(format) => settings.set_compose_format(format),
            Value::Update(update) => {
                settings.write(|config| config.set_update(update))?;
                settings.update = update;
                Ok(Effect::Live(Live::Update(update)))
            }
            Value::Contacts(contacts) => {
                settings.write(|config| config.set_contacts(contacts))?;
                settings.contacts = contacts;
                Ok(Effect::Live(Live::Contacts(contacts)))
            }
        })
    }

    /// Makes one change and hands on its `Effect`; a failure is kept.
    fn apply(&mut self, change: impl FnOnce(&mut Self) -> Result<Effect, Box<dyn Error>>) -> Act {
        self.failure = None;
        match change(self) {
            Ok(Effect::Live(live)) => Act::Step(Step::Live(live)),
            Ok(Effect::Reload) => {
                self.reload = true;
                Act::Stay
            }
            Ok(Effect::Saved) => Act::Stay,
            Err(error) => {
                self.fail(&*error);
                Act::Stay
            }
        }
    }

    fn fail(&mut self, error: &dyn Error) {
        tracing::warn!("settings: {error}");
        self.failure = Some(error.to_string());
    }

    /// What the editor left of an Account's signature: `true` when
    /// `config.toml` changed, which the running Accounts read at start.
    pub fn signature_edited(&mut self, edited: Result<bool, Box<dyn Error>>) {
        self.failure = None;
        let reread = edited.and_then(|changed| {
            self.reload |= changed;
            let config = PartialConfig::load(&self.dir.join("config.toml"))?;
            self.signatures = signatures(&config);
            Ok(())
        });

        if let Err(error) = reread {
            self.fail(&*error);
        }
    }

    fn rename(&mut self, name: Option<String>) -> Result<Effect, Box<dyn Error>> {
        self.write(|config| config.set_name(name.as_deref()))?;
        self.name = name;
        Ok(Effect::Reload)
    }

    /// `typed` whole seconds, or the default for none.
    fn set_send_delay(&mut self, typed: Option<&str>) -> Result<Effect, Box<dyn Error>> {
        let delay = match typed {
            Some(typed) => Duration::from_secs(
                typed
                    .parse()
                    .map_err(|error| format!("the delay is whole seconds: {error}"))?,
            ),
            None => config::SEND_DELAY,
        };

        self.write(|config| config.set_send_delay(delay))?;
        self.send_delay = delay;
        // The Outbox holds each Send for the delay it opened with.
        Ok(Effect::Reload)
    }

    fn set_compose_format(&mut self, format: ComposeFormat) -> Result<Effect, Box<dyn Error>> {
        self.write(|config| config.set_compose_format(format))?;
        self.compose_format = format;
        // Each Account read its format at start.
        Ok(Effect::Reload)
    }

    fn set_terminal(&mut self, terminal: Terminal) -> Result<Effect, Box<dyn Error>> {
        self.write(|config| config.set_terminal(&terminal))?;
        self.terminal = terminal;
        Ok(Effect::Saved)
    }

    fn switch_avatars(&mut self) -> Result<Effect, Box<dyn Error>> {
        let avatars = self.avatars.toggled();
        self.write(|config| config.set_avatars(avatars))?;
        self.avatars = avatars;
        Ok(Effect::Live(Live::Avatars(avatars)))
    }

    fn switch_mouse(&mut self) -> Result<Effect, Box<dyn Error>> {
        let mouse = !self.mouse;
        self.write(|config| config.set_mouse(mouse))?;
        self.mouse = mouse;
        Ok(Effect::Live(Live::Mouse(mouse)))
    }

    fn switch_handler(&mut self) -> Result<Effect, Box<dyn Error>> {
        if self.handler {
            mailto_handler::remove()?;
        } else {
            mailto_handler::set_up()?;
        }

        self.handler = !self.handler;
        Ok(Effect::Saved)
    }

    /// Copies every Account's secret to `to`, then names it in
    /// `config.toml`, then deletes the old copies: no step loses a secret.
    fn switch_store(&mut self, to: SecretStore) -> Result<Effect, Box<dyn Error>> {
        let from = self.secrets;
        let dir = &self.dir;
        let keys: Vec<_> = self
            .accounts
            .iter()
            .flat_map(|(email, _)| secret_key::keys(email, email.as_str()).map(|key| key.now))
            .collect();
        let copied = keys.iter().try_for_each(|key| {
            from.read(dir, key)?
                .map_or(Ok(()), |secret| to.write(dir, key, &secret))
        });

        let written = copied.and_then(|()| self.write(|config| config.set_secrets(to)));
        let (kept, dropped) = if written.is_ok() {
            (to, from)
        } else {
            (from, to)
        };
        for key in &keys {
            if let Err(error) = dropped.delete(&self.dir, key) {
                tracing::warn!("{key}: {error}");
            }
        }

        written?;
        self.secrets = kept;
        Ok(Effect::Reload)
    }

    /// Writes `config.toml` as it is now, with `change` made.
    fn write(&self, change: impl FnOnce(&mut ConfigFile)) -> Result<(), Box<dyn Error>> {
        let mut config = ConfigFile::load(&self.dir.join("config.toml"))?;
        change(&mut config);
        config.save()?;
        Ok(())
    }
}

/// The first line of each Account's signature, in the order of the Accounts.
fn signatures(config: &PartialConfig) -> Vec<Option<String>> {
    let each = config.accounts().map(|(email, _)| {
        let text = config.signature_of(email)?.text().ok()??;
        text.lines().next().map(str::to_owned)
    });
    each.collect()
}
