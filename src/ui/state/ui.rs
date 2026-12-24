use crate::{
    ui::input::travel::Travel, ui::list::inbox_view::InboxView, ui::state::screen::Screen,
};

/// What the main screen is: the Message List and its Preview as the Cache
/// reads them, and what shows over and beside them.
pub struct Ui {
    pub view: InboxView,
    pub screen: Screen,
}

impl Ui {
    /// Scrolls the Draft open over the panes, else Reading, else the Preview.
    pub fn scroll_mail(&mut self, travel: Travel) {
        let Self { view, screen } = self;
        if let Some(layer) = screen.over.top_mut() {
            layer.scroll(travel);
        } else if let Some(reading) = screen.showing.reading_mut() {
            reading.scroll(travel);
        } else {
            view.scroll(travel);
        }
    }
}
