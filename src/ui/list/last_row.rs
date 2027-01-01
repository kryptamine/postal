use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

use crate::{
    ui::frame::label_chips::{Fitted, Names},
    ui::frame::theme::Theme,
    ui::list::card::Card,
    ui::widgets::truncate,
};

/// A Snippet the Labels leave fewer columns is not worth its `…`.
const MIN_SNIPPET: u16 = 6;

/// Where a card's last row has its parts: the Snippet, then the Labels, then
/// the Trash or Spam a Search found it in. Each may be empty.
pub struct LastRow {
    pub snippet: Rect,
    labels: Rect,
    chips: Fitted,
    aside: Rect,
}

impl LastRow {
    /// Shares `row` out from its right end.
    pub fn of(row: Rect, card: &Card<'_>) -> Self {
        let mut rest = row;
        let aside = card.aside.map_or(0, |role| role.label().width());
        let aside = take(&mut rest, u16::try_from(aside).unwrap_or(u16::MAX));
        let chips = Fitted::of(card.labels(), Names::Short, rest.width);
        let labels = take(&mut rest, chips.width);
        if !labels.is_empty() && rest.width < MIN_SNIPPET {
            rest.width = 0;
        }

        Self {
            snippet: rest,
            labels,
            chips,
            aside,
        }
    }

    pub fn draw(&self, theme: &Theme, buf: &mut Buffer, card: &Card<'_>, selected: bool) {
        let tone = |style: Style| if selected { theme.selected } else { style };
        if !self.snippet.is_empty() {
            truncate::draw(buf, self.snippet, &card.newest().snippet, tone(theme.muted));
        }

        if !self.labels.is_empty() {
            let at = (self.labels, selected);
            let labels = (card.newest().account, card.labels());
            self.chips.draw(theme, buf, labels, at);
        }

        if let Some(role) = card.aside.filter(|_| !self.aside.is_empty()) {
            buf.set_string(self.aside.x, self.aside.y, role.label(), tone(theme.date));
        }
    }
}

/// Takes the last `width` columns off `rest`, and the blank before them.
fn take(rest: &mut Rect, width: u16) -> Rect {
    let width = width.min(rest.width);
    let taken = Rect {
        x: rest.right() - width,
        width,
        ..*rest
    };
    if width > 0 {
        rest.width = rest.width.saturating_sub(width + 1);
    }

    taken
}
