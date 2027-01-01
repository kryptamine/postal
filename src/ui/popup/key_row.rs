use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

use crate::ui::frame::theme::Theme;

const GAP: &str = " · ";

/// A key and what it does now; `None` while it does nothing.
pub type KeyHint<'a> = (&'a str, Option<&'a str>);

/// Draws on `row` the keys of a popup that do something now. Where they do
/// not all fit, the last, which closes it, stays, then the first ones.
pub fn draw(buf: &mut Buffer, row: Rect, theme: &Theme, keys: &[KeyHint]) {
    let mut acting = acting(keys);
    let last = acting.next_back();
    let mut left = usize::from(row.width).saturating_sub(last.map_or(0, columns));
    let fitting = acting.take_while(|&hint| {
        let needed = columns(hint) + GAP.width();
        let fits = needed <= left;
        left = left.saturating_sub(needed);
        fits
    });

    let mut x = row.x;
    let mut put = |text: &str, style: Style| {
        let room = usize::from(row.right().saturating_sub(x));
        x = buf.set_stringn(x, row.y, text, room, style).0;
    };
    let mut gap = "";
    for (key, does) in fitting.chain(last) {
        put(gap, theme.muted);
        put(key, theme.key);
        put(" ", theme.muted);
        put(does, theme.muted);
        gap = GAP;
    }
}

/// The columns `draw` needs to leave none of `keys` out.
pub fn width(keys: &[KeyHint]) -> u16 {
    let all: usize = acting(keys).map(|hint| columns(hint) + GAP.width()).sum();
    u16::try_from(all.saturating_sub(GAP.width())).unwrap_or(u16::MAX)
}

fn acting<'a>(keys: &[KeyHint<'a>]) -> impl DoubleEndedIterator<Item = (&'a str, &'a str)> {
    keys.iter().filter_map(|&(key, does)| Some((key, does?)))
}

fn columns((key, does): (&str, &str)) -> usize {
    key.width() + 1 + does.width()
}
