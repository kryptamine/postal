use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::{render::goes_on::GoesOn, render::styled_line::StyledLine};

/// `text` in lines at most `width` columns wide, broken at spaces, and
/// inside a word too long for a line. A line quoted with `>` repeats its
/// prefix on each line it wraps to. Trailing blank lines are dropped.
pub fn wrap(text: &str, width: usize) -> Vec<StyledLine> {
    let mut lines = Vec::new();
    let width = width.max(1);
    for line in text.lines() {
        let line = printable(line);
        let (prefix, rest) = quote_prefix(&line);
        if prefix.width() < width {
            wrap_line(prefix, rest, width, &mut lines);
        } else {
            wrap_line("", &line, width, &mut lines);
        }
    }

    while lines.last().is_some_and(|line| line.text.is_empty()) {
        lines.pop();
    }

    lines
}

/// A tab as four spaces, and no other control character.
fn printable(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for c in line.chars() {
        match c {
            '\t' => out.push_str("    "),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }

    out
}

/// The run of `>` and spaces a quoted line starts with, and the rest.
fn quote_prefix(line: &str) -> (&str, &str) {
    if !line.starts_with('>') {
        return ("", line);
    }

    let rest = line.trim_start_matches(['>', ' ']);
    line.split_at(line.len() - rest.len())
}

fn wrap_line(prefix: &str, text: &str, width: usize, lines: &mut Vec<StyledLine>) {
    let room = width - prefix.width();
    let after = |spaces| GoesOn {
        spaces,
        indent: prefix.width(),
    };

    let mut line = prefix.to_owned();
    let mut used = 0;
    // `started`: the line holds a word, maybe an empty one from leading
    // spaces. `goes_on`: it follows a break, where spaces are dropped.
    let (mut started, mut goes_on) = (false, None);
    for word in text.split(' ') {
        let word_width = word.width();
        if started {
            if used + 1 + word_width <= room {
                line.push(' ');
                line.push_str(word);
                used += 1 + word_width;
                continue;
            }

            let shown = line.trim_end();
            let dropped = line.chars().count() - shown.chars().count();
            lines.push(row(shown, goes_on));
            prefix.clone_into(&mut line);
            (started, goes_on) = (false, Some(after(dropped + 1)));
        }

        if let Some(on) = goes_on.as_mut().filter(|_| word.is_empty()) {
            on.spaces += 1;
            continue;
        }

        let mut word = word;
        while word.width() > room {
            let (head, tail) = split_at_width(word, room);
            line.push_str(head);
            lines.push(row(&line, goes_on));
            prefix.clone_into(&mut line);
            goes_on = Some(after(0));
            word = tail;
        }

        line.push_str(word);
        used = word.width();
        started = true;
    }

    // Not started, it broke for nothing but the blanks the line ends in.
    if started {
        lines.push(row(line.trim_end(), goes_on));
    }
}

fn row(text: &str, goes_on: Option<GoesOn>) -> StyledLine {
    let mut row = StyledLine::plain(text.to_owned());
    row.goes_on = goes_on;
    row
}

/// The longest head of `word` that fits `columns`, and the rest; the head
/// holds at least one grapheme, so a wide one on a narrow line still moves on.
fn split_at_width(word: &str, columns: usize) -> (&str, &str) {
    let mut used = 0;
    let mut end = 0;
    for (start, grapheme) in word.grapheme_indices(true) {
        used += grapheme.width();
        if used > columns && end > 0 {
            break;
        }

        end = start + grapheme.len();
    }

    word.split_at(end)
}
