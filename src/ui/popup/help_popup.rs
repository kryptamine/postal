use std::{fmt::Write, iter};

use ratatui::{
    buffer::Buffer,
    layout::{Margin, Rect},
    style::Style,
    widgets::StatefulWidget,
};
use unicode_width::UnicodeWidthStr;

use crate::{
    render::stack_str::StackStr,
    ui::frame::{theme::Theme, titled_box::titled_box},
    ui::input::keymap::{Binding, Key},
    ui::popup::help::Help,
    ui::popup::key_row::{self, KeyHint},
    ui::popup::layer,
    ui::state::mode::Mode,
    ui::widgets::{
        centred::centred, input, popup_area::popup_area, scrollbar::scrollbar, truncate,
    },
};

const TITLE: &str = " Help ";
const GAP: u16 = 2;
/// The border and one column or row of padding inside it, each side.
const FRAME: u16 = 4;
/// The column the scrollbar takes, inside the right padding.
const BAR: u16 = 1;
/// The filter line and the footer, each with a blank row on the body's side.
const CHROME: u16 = 4;
const PLACEHOLDER: &str = " to filter by key or description";
const KEYS: &[KeyHint] = &[
    ("/", Some("filter")),
    ("j/k", Some("scroll")),
    ("esc", Some("close")),
];
const FILTERING: &[KeyHint] = &[
    ("enter", Some("keep")),
    ("↑/↓", Some("scroll")),
    ("esc", Some("clear")),
];

/// The keymap of `mode`, grouped as `layer::bindings` lists it, centred over
/// `area`: a filter line, a heading per group then key, aliases and
/// description per row, scrolled, and the popup's own keys at the bottom.
pub struct HelpPopup<'a> {
    pub theme: &'a Theme,
    pub mode: Mode,
    pub signed_out: bool,
}

impl StatefulWidget for HelpPopup<'_> {
    type State = Help;

    fn render(self, area: Rect, buf: &mut Buffer, help: &mut Help) {
        let rows = layer::bindings(self.mode, self.signed_out);
        let keys = column(rows.clone(), |row| {
            let mut width = 0;
            Key::spell(row.keys, |part| width += part.width());
            width
        });

        let aliases = column(rows.clone(), |row| {
            let mut width = 0;
            Key::spell(row.aliases, |part| width += part.width());
            width
        });

        let descriptions = column(rows.clone(), |row| row.description.width());
        let footer = key_row::width(KEYS).max(key_row::width(FILTERING));
        let width = (keys + GAP + aliases + GAP + descriptions).max(footer) + FRAME + BAR;
        // The whole keymap's height, so that filtering never resizes it.
        let all = u16::try_from(lines(rows.clone(), "").count()).unwrap_or(u16::MAX);
        let popup = popup_area(area, width, all.saturating_add(CHROME + FRAME));
        help.area = popup;
        titled_box(buf, popup, TITLE, self.theme);

        let inner = Rect {
            x: popup.x.saturating_add(2),
            y: popup.y.saturating_add(2),
            width: popup.width.saturating_sub(FRAME + BAR),
            height: popup.height.saturating_sub(FRAME),
        };

        if inner.height < CHROME + 1 {
            help.cursor = None;
            centred("terminal too small", popup.inner(Margin::new(1, 1)), buf);
            return;
        }

        self.filter_line(buf, inner, help);
        let footer = if help.filtering { FILTERING } else { KEYS };
        let bottom = inner.bottom() - 1;
        let row = Rect::new(inner.x, bottom, inner.width, 1);
        key_row::draw(buf, row, self.theme, footer);
        let body = Rect {
            y: inner.y + 2,
            height: inner.height - CHROME,
            ..inner
        };

        let total = lines(rows.clone(), &help.query).count();
        help.height = usize::from(body.height);
        help.bottom = total.saturating_sub(help.height);
        help.scroll = help.scroll.min(help.bottom);
        if total == 0 {
            let none = "no key matches";
            cell(buf, (body.x, body.y), body.right(), none, self.theme.muted);
            return;
        }

        let shown = lines(rows, &help.query).skip(help.scroll);
        for (line, y) in shown.zip(body.y..body.bottom()) {
            self.line(buf, (body, y), line, (keys, aliases));
        }

        let track = Rect::new(body.right(), body.y, BAR, body.height);
        scrollbar(buf, track, (help.scroll, total), self.theme.muted);
    }
}

impl HelpPopup<'_> {
    /// `/` and the filter, or what `/` does while there is none; the
    /// terminal's cursor after the filter while it is typed.
    fn filter_line(&self, buf: &mut Buffer, inner: Rect, help: &mut Help) {
        let (x, y, right) = (inner.x, inner.y, inner.right());
        cell(buf, (x, y), right, "/", self.theme.key);
        let x = x.saturating_add(1);
        let area = Rect::new(x, y, right.saturating_sub(x), 1);
        help.cursor = None;
        if help.filtering {
            help.cursor = input::draw(buf, area, &help.query, Style::new());
        } else if help.query.is_empty() {
            cell(buf, (x, y), right, PLACEHOLDER, self.theme.muted);
        } else {
            truncate::draw(buf, area, &help.query, Style::new());
        }
    }

    fn line(
        &self,
        buf: &mut Buffer,
        (body, y): (Rect, u16),
        line: Line,
        (keys, aliases): (u16, u16),
    ) {
        let right = body.right();
        let at = |offset| (body.x.saturating_add(offset), y);
        match line {
            Line::Gap => {}
            Line::Group(group) => {
                cell(buf, at(0), right, group, self.theme.title);
            }
            Line::Row(row) => {
                let style = self.theme.key;
                let mut x = at(0).0;
                Key::spell(row.keys, |part| x = cell(buf, (x, y), right, part, style));
                let mut x = at(keys + GAP).0;
                Key::spell(row.aliases, |part| {
                    x = cell(buf, (x, y), right, part, style);
                });
                let description = at(keys + GAP + aliases + GAP);
                cell(buf, description, right, row.description, self.theme.muted);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Line {
    Group(&'static str),
    Row(&'static Binding),
    /// The blank row between groups.
    Gap,
}

/// The body's lines for the `rows` that `query` keeps: a heading over each
/// group, a blank row between them.
fn lines<'q>(
    rows: impl Iterator<Item = &'static Binding> + 'q,
    query: &'q str,
) -> impl Iterator<Item = Line> + 'q {
    let kept = rows.filter(move |&row| matches(row, query));
    let headed = kept.scan("", |group, row| {
        let starts = (row.group != *group).then_some(group.is_empty());
        *group = row.group;
        Some((starts, row))
    });

    headed.flat_map(|(starts, row)| {
        let gap = (starts == Some(false)).then_some(Line::Gap);
        let head = starts.map(|_| Line::Group(row.group));
        gap.into_iter()
            .chain(head)
            .chain(iter::once(Line::Row(row)))
    })
}

/// Whether `query` is in the row's keys, aliases or description, in any case.
fn matches(row: &Binding, query: &str) -> bool {
    let (mut keys, mut aliases) = (StackStr::<64>::new(), StackStr::<64>::new());
    // A key's name too long for the buffer is left out of the match.
    Key::spell(row.keys, |part| {
        keys.write_str(part).ok();
    });
    Key::spell(row.aliases, |part| {
        aliases.write_str(part).ok();
    });

    let named = [row.description, keys.as_str(), aliases.as_str()];
    query.is_empty() || named.iter().any(|name| contains(name, query))
}

fn contains(haystack: &str, needle: &str) -> bool {
    needle.is_empty()
        || haystack.char_indices().any(|(at, _)| {
            let mut rest = haystack
                .get(at..)
                .unwrap_or_default()
                .chars()
                .flat_map(char::to_lowercase);
            needle
                .chars()
                .flat_map(char::to_lowercase)
                .all(|c| rest.next() == Some(c))
        })
}

/// The widest of one column over `rows`.
fn column(
    rows: impl Iterator<Item = &'static Binding>,
    width: impl Fn(&'static Binding) -> usize,
) -> u16 {
    rows.map(|row| u16::try_from(width(row)).unwrap_or(u16::MAX))
        .max()
        .unwrap_or(0)
}

/// Draws `text`; returns the column after it, where it is not cut.
fn cell(buf: &mut Buffer, (x, y): (u16, u16), right: u16, text: &str, style: Style) -> u16 {
    buf.set_stringn(x, y, text, usize::from(right.saturating_sub(x)), style);
    x.saturating_add(u16::try_from(text.width()).unwrap_or(u16::MAX))
}
