use std::path::PathBuf;

use crate::{
    domain::body_key::BodyKey, domain::thread::Key, ui::drafts::local_drafts::LocalDrafts,
    ui::drafts::local_drafts_layer::open, ui::error::Error, ui::exit::Exit, ui::input::handle,
    ui::input::keymap::Action, ui::input::pane_keys, ui::input::step::Step,
    ui::list::inbox_view::InboxView, ui::popup::hit::Hit, ui::popup::layer::Layer,
    ui::react::take::take, ui::run::Model, ui::state::toast::Toast, ui::state::ui::Ui,
};

/// What a click does, as of the press: mail that comes in before the
/// release may move something else under it.
pub enum Click {
    EndHints,
    Open(Step),
    Refuse(Toast),
    Select(Target),
    /// The second press of a double click on a row.
    Enter(Target),
    Unfold(BodyKey),
    Hit(Hit),
    /// Closes the popup on top, the click being beside it.
    CloseTop,
}

/// A row that a click selects and a double click opens.
#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    Thread(Key),
    /// The row of a Search counting its matches in Trash and Spam.
    LeftOut,
    /// Of Local Drafts.
    Draft(PathBuf),
}

/// What the first press of a double or a triple click did, where the next
/// ones do not highlight.
pub enum Took {
    Selected(Target),
    /// All there is to do: what is under the pointer may be new.
    Done,
}

impl Click {
    fn took(&self) -> Option<Took> {
        match self {
            Self::Select(target) => Some(Took::Selected(target.clone())),
            Self::Enter(_) | Self::Unfold(_) | Self::Hit(_) | Self::CloseTop => Some(Took::Done),
            Self::EndHints | Self::Open(_) | Self::Refuse(_) => None,
        }
    }

    pub fn act(self, model: &mut Model) -> Result<Option<Exit>, Error> {
        model.pointer.clicks.took = self.took();
        let Ui { view, screen } = &mut model.ui;
        let step = match self {
            Self::EndHints => {
                screen.over.cancel_hints();
                Step::Stay
            }
            Self::Refuse(toast) => {
                screen.toast = Some(toast);
                Step::Stay
            }
            Self::Open(step) => step,
            Self::Select(target) => {
                target.select(&mut model.ui);
                Step::Stay
            }
            Self::Enter(target) => target.enter(&mut model.ui),
            Self::Unfold(key) => {
                if let Some(reading) = screen.showing.reading_mut() {
                    reading.unfold(key, view.stack());
                }

                Step::Stay
            }
            Self::Hit(hit) => {
                let act = screen.over.top_mut().map(|top| top.click(&hit));
                act.map_or(Step::Stay, |act| handle::act(act, screen))
            }
            Self::CloseTop => {
                if screen.help.take().is_some() {
                    Step::Stay
                } else {
                    let act = screen.over.top().map(Layer::close);
                    act.map_or(Step::Stay, |act| handle::act(act, screen))
                }
            }
        };

        take(model, step, None)
    }
}

impl Target {
    /// The one at `row` of the Message List.
    pub fn listed(view: &InboxView, row: usize) -> Option<Self> {
        let left_out = || view.left_out(row).map(|_| Self::LeftOut);
        view.key(row).map(Self::Thread).or_else(left_out)
    }

    fn select(&self, ui: &mut Ui) {
        let Ui { view, screen } = ui;
        match self {
            Self::Thread(key) => {
                view.unpick();
                view.select(*key);
            }
            Self::LeftOut => {
                view.unpick();
                view.select_left_out();
            }
            Self::Draft(path) => {
                if let Some(local) = screen.over.get_mut::<LocalDrafts>() {
                    local.select(path);
                }
            }
        }
    }

    /// As `Enter` does, unless the row is gone since it was selected.
    fn enter(&self, ui: &mut Ui) -> Step {
        let Ui { view, screen } = ui;
        match self {
            Self::Thread(_) | Self::LeftOut => {
                if Self::listed(view, view.selected()).as_ref() != Some(self) {
                    return Step::Stay;
                }

                // The Query may still be typed, which `Enter` would end.
                view.close_menu();
                screen.list();
                pane_keys::act(Some(Action::Read), view, screen, 1)
            }
            Self::Draft(path) => {
                let local = screen.over.get::<LocalDrafts>();
                let chosen = local.and_then(LocalDrafts::chosen);
                let opened = chosen.filter(|row| row.path == *path).map(open);
                opened.map_or(Step::Stay, |act| handle::act(act, screen))
            }
        }
    }
}
