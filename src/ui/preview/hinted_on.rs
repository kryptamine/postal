use crate::{
    domain::body_key::BodyKey, domain::per_account::AccountId, ui::list::inbox_view::InboxView,
    ui::state::showing::Showing,
};

/// The Messages hint labels were laid out on: the selected one, or in
/// Reading the Thread's stack. Labels hold only while the panes show them.
pub struct HintedOn {
    reading: bool,
    bodies: Vec<(AccountId, BodyKey)>,
}

impl HintedOn {
    pub fn now(view: &InboxView, showing: &Showing) -> Self {
        Self {
            reading: showing.reading().is_some(),
            bodies: shown(view, showing).collect(),
        }
    }

    pub fn holds(&self, view: &InboxView, showing: &Showing) -> bool {
        self.reading == showing.reading().is_some()
            && shown(view, showing).eq(self.bodies.iter().copied())
    }
}

fn shown<'a>(
    view: &'a InboxView,
    showing: &Showing,
) -> impl Iterator<Item = (AccountId, BodyKey)> + 'a {
    let reading = showing.reading().is_some();
    let stack = reading.then(|| view.stack()).into_iter().flatten();
    let selected = view.selected_message().filter(|_| !reading);
    stack.chain(selected).map(|m| (m.account, m.body_key))
}
