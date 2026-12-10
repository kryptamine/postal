use std::fmt::Write;

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    style::Style,
    widgets::StatefulWidget,
};
use tokio::time::Instant;
use unicode_width::UnicodeWidthStr;

use crate::{
    domain::indexing::Indexing,
    domain::query::Query,
    mail::outage::Outage,
    mail::status::Status,
    render::icons::Icons,
    render::stack_str::StackStr,
    ui::frame::theme::Theme,
    ui::input::keymap::{HELP_HINT, Hint},
    ui::list::search::LIMIT,
    ui::popup::layer,
    ui::state::mode::Mode,
    ui::state::spinner,
    ui::state::toast::{Text, Toast},
    ui::widgets::{input, truncate},
};

const GAP: u16 = 2;

/// The bottom row: key hints on the left, a Toast or else the Status and
/// Outbox count on the right; hints that do not fit drop from the right.
/// A typed Query leads the hints alone, the terminal's cursor after it.
pub struct HintLine<'a> {
    pub theme: &'a Theme,
    pub toast: Option<&'a Toast>,
    pub status: Status,
    /// The address of the Account `status` is of, with several.
    pub account: Option<&'a str>,
    /// Mail was updated just now; it gives way to hints that need the room.
    pub fresh: bool,
    /// The Messages in the Outbox not yet accepted.
    pub outbox: usize,
    pub hints: Hints,
    pub query: Option<&'a str>,
    /// The Query's terms, whose operators it highlights.
    pub parsed: Option<&'a Query>,
    /// The Query matched more than a Search reads.
    pub capped: bool,
    /// How far the search index is from every Message.
    pub indexing: Indexing,
    pub picks: usize,
    /// What the Status's countdown counts from.
    pub now: Instant,
}

/// Where the hint line's keys come from.
#[derive(Clone, Copy)]
pub enum Hints {
    /// The keymap's for the mode, after the Query and the picks.
    Keys(Mode),
    /// A layer's own, while it takes every key.
    Fixed(&'static [Hint]),
}

impl StatefulWidget for HintLine<'_> {
    type State = Option<Position>;

    fn render(self, area: Rect, buf: &mut Buffer, cursor: &mut Option<Position>) {
        let row = row(area);
        if row.is_empty() {
            return;
        }

        let status = self.status_text(self.status.text(self.now).as_str());
        // Written only while a held Send counts down.
        let countdown;
        let (right, style) = match self.toast.map(|toast| (toast, &toast.text)) {
            Some((toast, Text::Said(text))) if toast.error => (text.as_ref(), self.theme.error),
            Some((_, Text::Said(text))) => (text.as_ref(), Style::new()),
            Some((toast, Text::Held)) => {
                countdown = toast.countdown(self.now);
                (countdown.as_str(), Style::new())
            }
            None if self.status == Status::SignedOut => (status.as_str(), self.theme.error),
            None if self.status.warns() => (status.as_str(), self.theme.warning),
            None => (status.as_str(), self.theme.muted),
        };

        let reserved = if right.is_empty() {
            0
        } else {
            right.width() + usize::from(GAP)
        };

        let room = usize::from(row.width).saturating_sub(reserved);
        let end = match (self.hints, self.query) {
            // The last hint needs no gap after it.
            (Hints::Fixed(hints), _) => self
                .fitting(buf, (row.x, row), room + usize::from(GAP), hints.iter())
                .min(row.right()),
            (Hints::Keys(_), Some(query)) if self.typing() => {
                let (end, at) = self.query(buf, row.x, row, query);
                *cursor = at;
                end
            }
            (Hints::Keys(mode), _) => self.hints(buf, row, room, mode),
        };

        let room = usize::from(row.right().saturating_sub(end.saturating_add(GAP)));
        let fresh = (self.fresh && self.toast.is_none() && !self.typing())
            .then(|| self.status_text("updated just now"))
            .filter(|text| text.as_str().width() <= room);
        let right = fresh.as_ref().map_or(right, StackStr::as_str);
        if !right.is_empty() {
            let width = u16::try_from(right.width()).unwrap_or(u16::MAX);
            let at = row
                .right()
                .saturating_sub(width)
                .max(end.saturating_add(GAP))
                .min(row.right());
            let right_area = Rect::new(at, row.y, row.right().saturating_sub(at), 1);
            truncate::draw(buf, right_area, right, style);
        }
    }
}

impl HintLine<'_> {
    /// `status`, then the Outbox count while it is not empty.
    fn status_text(&self, status: &str) -> StackStr<200> {
        let mut text = StackStr::new();
        // Every text fits, so the writes cannot fail; an address too long is left out.
        if let Some(icon) = status_icon(self.theme.icons, self.status, self.now) {
            write!(text, "{icon} ").ok();
        }

        if let Some(account) = self.account.filter(|a| a.len() <= 120) {
            write!(text, "{account} · ").ok();
        }

        text.write_str(status).ok();
        if self.outbox > 0 {
            let gap = if status.is_empty() { "" } else { " · " };

            write!(text, "{gap}{} outbox", self.outbox).ok();
        }

        text
    }

    const fn typing(&self) -> bool {
        matches!(self.hints, Hints::Keys(mode) if mode.typing())
    }

    /// Draws from `x` on `row` each of `hints` that fits `left` columns with
    /// a gap after it; returns where the next would go.
    fn fitting<'h>(
        &self,
        buf: &mut Buffer,
        (mut x, row): (u16, Rect),
        mut left: usize,
        hints: impl Iterator<Item = &'h Hint>,
    ) -> u16 {
        for hint in hints {
            let needed = width(hint) + usize::from(GAP);
            if needed > left {
                break;
            }

            left -= needed;
            x = self.hint(buf, x, row, hint).saturating_add(GAP);
        }

        x
    }

    /// The Query, if any, then the hints that fit `room` and `?: help`;
    /// returns where they end.
    fn hints(&self, buf: &mut Buffer, row: Rect, room: usize, mode: Mode) -> u16 {
        let mut x = row.x;
        if let Some(query) = self.query {
            x = self.query(buf, x, row, query).0.saturating_add(GAP);
        }

        if self.picks > 0 {
            let mut picks = StackStr::<32>::new();
            // The text fits, so the write cannot fail.
            write!(picks, "{} picked", self.picks).ok();
            let room = usize::from(row.right().saturating_sub(x));
            let (end, _) = buf.set_stringn(x, row.y, picks.as_str(), room, self.theme.key);
            x = end.saturating_add(GAP).min(row.right());
        }

        let used = usize::from(x - row.x);
        let left = room.saturating_sub(used + width(&HELP_HINT));
        let signed_out = self.status.needs_sign_in();
        let hints = layer::bindings(mode, signed_out).filter_map(|b| b.hint.as_ref());
        x = self.fitting(buf, (x, row), left, hints);
        self.hint(buf, x.min(row.right()), row, &HELP_HINT)
    }

    /// Draws `/` and `query` from `x`, then whether it matched more than is
    /// shown and how far the search index is, cut at the row's end; returns
    /// where they end, and where the cursor goes while the Query is typed.
    fn query(&self, buf: &mut Buffer, x: u16, row: Rect, query: &str) -> (u16, Option<Position>) {
        let room = |x: u16| usize::from(row.right().saturating_sub(x));
        let (x, _) = buf.set_stringn(x, row.y, "/", room(x), self.theme.key);
        let start = x;
        let typing = self.typing();
        let shown = if typing {
            input::shown(query, row.right().saturating_sub(x))
        } else {
            query
        };

        let skipped = query.len() - shown.len();
        let (x, _) = buf.set_stringn(x, row.y, shown, room(x), Style::new());
        let cursor = (typing && x < row.right()).then_some(Position::new(x, row.y));
        for term in self.parsed.iter().flat_map(|parsed| &parsed.terms) {
            if term.head.end <= skipped {
                continue;
            }

            let from_byte = term.head.start.saturating_sub(skipped);
            let to_byte = term.head.end.saturating_sub(skipped);
            let at = |byte: usize| {
                let width = shown.get(..byte).map_or(0, UnicodeWidthStr::width);
                start.saturating_add(u16::try_from(width).unwrap_or(u16::MAX))
            };
            let (from, to) = (at(from_byte).min(x), at(to_byte).min(x));
            buf.set_style(Rect::new(from, row.y, to - from, 1), self.theme.key);
        }

        let mut notice = StackStr::<96>::new();
        // The texts fit, so the writes cannot fail.
        if self.capped {
            write!(notice, "newest {LIMIT} matches only: type more  ").ok();
        }

        // A word not found yet may only be waiting for its body.
        if self.indexing.under_way() {
            let Indexing { indexed, total } = self.indexing;
            write!(notice, "search index {}% (", self.indexing.percent()).ok();
            grouped(&mut notice, indexed);
            notice.write_str(" of ").ok();
            grouped(&mut notice, total);
            notice.write_str(")").ok();
        }

        let notice = notice.as_str().trim_end();
        if notice.is_empty() {
            return (x, cursor);
        }

        let x = x.saturating_add(GAP).min(row.right());
        let (end, _) = buf.set_stringn(x, row.y, notice, room(x), self.theme.muted);
        (end, cursor)
    }

    /// Draws `hint` from `x`, cut at the row's end; returns where it ends.
    fn hint(&self, buf: &mut Buffer, x: u16, row: Rect, hint: &Hint) -> u16 {
        let room = |x: u16| usize::from(row.right().saturating_sub(x));
        let (x, _) = buf.set_stringn(x, row.y, hint.keys, room(x), self.theme.key);
        let (x, _) = buf.set_stringn(x, row.y, " ", room(x), self.theme.muted);
        buf.set_stringn(x, row.y, hint.description, room(x), self.theme.muted)
            .0
    }
}

/// Writes `n` with its thousands parted by commas, as `120,312`.
fn grouped(into: &mut StackStr<96>, n: usize) {
    let (high, low) = (n / 1000, n % 1000);
    if high == 0 {
        write!(into, "{low}").ok();
    } else {
        grouped(into, high);
        write!(into, ",{low:03}").ok();
    }
}

/// The row inside the line's one-column margins.
const fn row(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(1),
        width: area.width.saturating_sub(2),
        ..area
    }
}

fn width(hint: &Hint) -> usize {
    hint.keys.width() + 1 + hint.description.width()
}

/// Before the Status's text, turning while a sync is under way; `None` in the
/// plain look and while live.
fn status_icon(icons: Icons, status: Status, now: Instant) -> Option<&'static str> {
    if matches!(icons, Icons::Plain) {
        return None;
    }

    match status {
        Status::Live | Status::Fetching => None,
        Status::Syncing { .. } | Status::Updating => Some(spinner::glyph(now)),
        Status::Connecting => Some("\u{f0318}"),
        Status::Retrying {
            outage: Outage::Offline,
            ..
        } => Some("\u{f0319}"),
        Status::Retrying {
            outage: Outage::Busy,
            ..
        } => Some("\u{f051f}"),
        Status::Retrying {
            outage: Outage::Failed,
            ..
        } => Some("\u{f0028}"),
        Status::Closed | Status::SignedOut => Some("\u{f033e}"),
    }
}
