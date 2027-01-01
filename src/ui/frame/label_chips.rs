use std::fmt::Write;

use ratatui::{buffer::Buffer, layout::Rect};
use unicode_width::UnicodeWidthStr;

use crate::{
    render::stack_str::StackStr,
    ui::frame::{hues, theme::Theme},
    ui::widgets::truncate,
};

/// The blank either side of a name on its tint.
const PADDING: u16 = 1;
/// Between two chips, and before the count of the rest.
const GAP: u16 = 1;
/// The narrowest cut chip: one letter, `…` and the padding.
const MIN_CUT: u16 = 2 * PADDING + 2;

#[derive(Clone, Copy)]
pub enum Names {
    /// At most two, by the last part of a nested name.
    Short,
    /// As many as fit, in full.
    Full,
}

impl Names {
    const fn most(self) -> usize {
        match self {
            Self::Short => 2,
            Self::Full => usize::MAX,
        }
    }

    fn chip(self, label: &str) -> &str {
        match self {
            Self::Short => label.rsplit('/').next().unwrap_or(label),
            Self::Full => label,
        }
    }
}

/// The chips that fit a row.
pub struct Fitted {
    names: Names,
    chips: usize,
    /// How many the count stands for.
    rest: usize,
    /// The columns of the chips and the count; 0 for none.
    pub width: u16,
}

impl Fitted {
    /// As many of `labels` as fit `room` whole beside the count of the rest;
    /// one cut to fit when none does, and none when that has no room either.
    pub fn of<'a>(labels: impl Iterator<Item = &'a str> + Clone, names: Names, room: u16) -> Self {
        let all = labels.clone().count();
        let (mut chips, mut used) = (0, 0u16);
        for label in labels.take(names.most()) {
            let gap = if chips > 0 { GAP } else { 0 };
            let next = used.saturating_add(gap + 2 * PADDING);
            let next = next.saturating_add(width(names.chip(label)));
            if next.saturating_add(count_width(all - chips - 1)) > room {
                break;
            }

            (chips, used) = (chips + 1, next);
        }

        if chips == 0 && all > 0 && room >= MIN_CUT + count_width(all - 1) {
            (chips, used) = (1, room - count_width(all - 1));
        }

        let rest = if chips == 0 { 0 } else { all - chips };
        Self {
            names,
            chips,
            rest,
            width: used + count_width(rest),
        }
    }

    /// Draws them from the left of `area`, of the `labels` fitted, each on the
    /// tint of its top-level name, then `+N`; `selected` is a card's selection.
    pub fn draw<'a>(
        &self,
        theme: &Theme,
        buf: &mut Buffer,
        labels: impl Iterator<Item = &'a str>,
        (area, selected): (Rect, bool),
    ) {
        let end = area.x + self.width - count_width(self.rest);
        let mut x = area.x;
        for (n, label) in labels.take(self.chips).enumerate() {
            x += if n > 0 { GAP } else { 0 };
            let name = self.names.chip(label);
            let width = width(name).saturating_add(2 * PADDING).min(end - x);
            let chip = Rect { x, width, ..area };
            let style = theme.chip(hues::of(label.split('/').next().unwrap_or(label)), selected);
            buf.set_style(chip, style);
            let inner = Rect {
                x: x + PADDING,
                width: width.saturating_sub(2 * PADDING),
                ..area
            };

            truncate::draw(buf, inner, name, style);
            x = chip.right();
        }

        if self.rest > 0 {
            let muted = if selected {
                theme.selected
            } else {
                theme.muted
            };

            buf.set_string(x + GAP, area.y, count(self.rest).as_str(), muted);
        }
    }
}

fn count(rest: usize) -> StackStr<24> {
    let mut count = StackStr::new();
    write!(count, "+{rest}").ok();
    count
}

/// The columns of the count and the gap before it; 0 without one.
fn count_width(rest: usize) -> u16 {
    if rest == 0 {
        0
    } else {
        GAP + width(count(rest).as_str())
    }
}

fn width(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}
