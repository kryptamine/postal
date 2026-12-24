use std::{fmt::Write, ops::Range};

use ratatui::{buffer::Buffer, layout::Rect};
use unicode_width::UnicodeWidthStr;

use crate::{
    domain::attachment::{Attachment, Attachments},
    render::file_size,
    render::stack_str::StackStr,
    ui::frame::theme::Theme,
    ui::preview::hint_keys::HintKeys,
    ui::widgets::truncate,
};

const SEPARATOR: &str = " · ";

/// An attachment on the line, and its columns there, its label's included.
struct Placed<'a> {
    index: usize,
    attachment: Attachment<'a>,
    label: Option<StackStr<2>>,
    /// Off for a lone one too wide for the line.
    sized: bool,
    columns: Range<usize>,
}

/// The attachments that a line `room` wide names, each where it goes; none
/// when it has room only for how many there are.
fn placed<'a>(
    attachments: &'a Attachments,
    room: usize,
    labels: Option<&'a HintKeys>,
) -> impl Iterator<Item = Placed<'a>> {
    let fitting = fitting(attachments, room, labels);
    let lone = fitting == 0 && attachments.iter().count() == 1;
    let shown = if lone { 1 } else { fitting };
    let mut start = 0;
    let shown = attachments.iter().take(shown).enumerate();
    shown.map(move |(index, attachment)| {
        let label = labels.and_then(|labels| labels.label(index));
        let labelled = label.as_ref().map_or(0, |l| l.as_str().width() + 1);
        let named = if lone {
            attachment.name.width()
        } else {
            width(&attachment)
        };

        let columns = start..start + labelled + named;
        start = columns.end + SEPARATOR.width();
        Placed {
            index,
            attachment,
            label,
            sized: !lone,
            columns,
        }
    })
}

/// Draws `attachments` in `area`, `name size` each, as many as fit with a
/// count of the rest; in hint mode, each after its label in `labels`.
pub fn draw(
    theme: &Theme,
    buf: &mut Buffer,
    area: Rect,
    attachments: &Attachments,
    labels: Option<&HintKeys>,
) {
    // Draws `text` at `column` of the line; returns the column after it.
    let mut put = |column: usize, text: &str, style| {
        let x = area
            .x
            .saturating_add(u16::try_from(column).unwrap_or(u16::MAX));
        let cell = Rect {
            x,
            width: area.right().saturating_sub(x),
            ..area
        };

        if !cell.is_empty() {
            truncate::draw(buf, cell, text, style);
        }

        column + text.width()
    };

    let (mut named, mut end) = (0, 0);
    for placed in placed(attachments, usize::from(area.width), labels) {
        if placed.index > 0 {
            put(end, SEPARATOR, theme.muted);
        }

        let mut x = placed.columns.start;
        if let Some(label) = placed.label {
            x = put(x, label.as_str(), theme.label);
            x = put(x, " ", theme.muted);
        }

        x = put(x, placed.attachment.name, theme.sender);
        if placed.sized {
            x = put(x, " ", theme.muted);
            let size = file_size::shown(placed.attachment.size);
            put(x, size.as_str(), theme.muted);
        }

        (named, end) = (placed.index + 1, placed.columns.end);
    }

    let total = attachments.iter().count();
    if named == 0 {
        let mut count = StackStr::<64>::new();
        // The keys are capped below the room left, so the writes cannot fail.
        write!(count, "{total} attachments").ok();
        write_keys(&mut count, 0..total, labels);
        put(0, count.as_str(), theme.muted);
    } else if named < total {
        let x = put(end, SEPARATOR, theme.muted);
        put(x, rest(named..total, labels).as_str(), theme.muted);
    }
}

/// The attachment `draw` names `column` cells into a line `room` wide, out
/// of hint mode; `None` on a separator or a count.
pub fn at(
    attachments: &Attachments,
    room: usize,
    column: usize,
) -> Option<(usize, Attachment<'_>)> {
    placed(attachments, room, None)
        .find(|placed| placed.columns.contains(&column))
        .map(|placed| (placed.index, placed.attachment))
}

/// Every one of `attachments`, `name size`, ` · ` apart.
pub fn write(out: &mut String, attachments: &Attachments) {
    for (index, attachment) in attachments.iter().enumerate() {
        let separator = if index == 0 { "" } else { SEPARATOR };
        let size = file_size::shown(attachment.size);
        // Writing to a String cannot fail.
        write!(out, "{separator}{} {}", attachment.name, size.as_str()).ok();
    }
}

/// How many of `attachments` fit `room` columns with the count of the rest.
fn fitting(attachments: &Attachments, room: usize, labels: Option<&HintKeys>) -> usize {
    let total = attachments.iter().count();
    let mut fitting = 0;
    let mut used = 0;
    for (index, attachment) in attachments.iter().enumerate() {
        let label = labels.and_then(|labels| labels.label(index));
        let labelled = label.map_or(0, |label| label.as_str().width() + 1);
        used += if index == 0 { 0 } else { SEPARATOR.width() } + labelled + width(&attachment);
        let shown = index + 1;
        let rest = if shown == total {
            0
        } else {
            SEPARATOR.width() + rest(shown..total, labels).as_str().width()
        };

        if used + rest > room {
            break;
        }

        fitting = shown;
    }

    fitting
}

fn width(attachment: &Attachment<'_>) -> usize {
    attachment.name.width() + 1 + file_size::shown(attachment.size).as_str().width()
}

fn rest(hidden: Range<usize>, labels: Option<&HintKeys>) -> StackStr<64> {
    let mut rest = StackStr::new();
    // The keys are capped below the room left, so the writes cannot fail.
    write!(rest, "+{} more", hidden.len()).ok();
    write_keys(&mut rest, hidden, labels);
    rest
}

/// The hint keys of the `hidden` attachments, as ` (s, d)`, in hint mode;
/// those past `KEYS` bytes become `…`.
fn write_keys(into: &mut StackStr<64>, hidden: Range<usize>, labels: Option<&HintKeys>) {
    const KEYS: usize = 32;
    const MORE: &str = ", …";
    let Some(labels) = labels else {
        return;
    };

    let mut keys = StackStr::<KEYS>::new();
    for key in hidden.filter_map(|index| labels.label(index)) {
        let (written, key) = (keys.as_str().len(), key.as_str());
        let gap = if written == 0 { "" } else { ", " };
        if written + gap.len() + key.len() + MORE.len() > KEYS {
            keys.write_str(MORE).ok();
            break;
        }

        keys.write_str(gap).ok();
        keys.write_str(key).ok();
    }

    if !keys.as_str().is_empty() {
        write!(into, " ({})", keys.as_str()).ok();
    }
}
