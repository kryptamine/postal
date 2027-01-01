use std::fmt::Write;

use ratatui::{buffer::Buffer, layout::Rect};
use unicode_width::UnicodeWidthStr;

use crate::{
    domain::message::Message, render::stack_str::StackStr, ui::frame::hues, ui::frame::theme::Theme,
};

pub const WIDTH: u16 = 4;

/// The tile of `message`'s sender in `tile`, at most three rows: half blocks
/// above and below the initials make it two rows tall to the eye, the
/// initials centred. `selected` is the card's selection.
pub fn draw(buf: &mut Buffer, tile: Rect, message: &Message, selected: bool, theme: &Theme) {
    let (edge, face) = theme.avatar(hues::of(address(&message.from)), selected);
    let initials = initials(message);
    let room = usize::from(WIDTH).saturating_sub(initials.as_str().width());
    let (left, right) = (room / 2, room - room / 2);
    let mut centred = StackStr::<32>::new();
    write!(centred, "{:left$}{}{:right$}", "", initials.as_str(), "").ok();
    let rows = [("▄▄▄▄", edge), (centred.as_str(), face), ("▀▀▀▀", edge)];
    for (y, (text, style)) in (tile.y..tile.bottom()).zip(rows) {
        buf.set_stringn(tile.x, y, text, usize::from(tile.width), style);
    }
}

/// The address of a `From` as `Name <address>` shows it, or the whole of it.
fn address(from: &str) -> &str {
    let inner = from
        .rsplit_once('<')
        .and_then(|(_, rest)| rest.split_once('>'))
        .map_or(from, |(address, _)| address);
    inner.trim()
}

/// The first letters of the first two words of the sender's name, else of
/// the address's local part; one word gives its first two letters.
fn initials(message: &Message) -> StackStr<16> {
    let name = message.sender.trim();
    let name = if name.is_empty() {
        let address = address(&message.from);
        address.split('@').next().unwrap_or(address)
    } else {
        name
    };

    let mut words = name
        .split(|c: char| c.is_whitespace() || matches!(c, '.' | '@' | '_' | '-'))
        .map(|word| word.chars().filter(|c| c.is_alphanumeric()))
        .filter_map(|mut letters| letters.next().map(|first| (first, letters)));
    let pair = match (words.next(), words.next()) {
        (Some((first, _)), Some((second, _))) => [Some(first), Some(second)],
        (Some((first, mut rest)), None) => [Some(first), rest.next()],
        (None, _) => [None, None],
    };

    let mut letters = StackStr::new();
    for letter in pair.into_iter().flatten() {
        let mut upper = StackStr::<8>::new();
        write!(upper, "{}", letter.to_uppercase()).ok();
        // Two wide letters already fill the tile.
        if letters.as_str().width() + upper.as_str().width() > usize::from(WIDTH) {
            break;
        }

        letters.write_str(upper.as_str()).ok();
    }

    letters
}
