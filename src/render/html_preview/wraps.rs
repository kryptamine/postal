use crate::{render::styled_line::StyledLine, render::unwrapped::Unwrapped};

/// Marks each of `rows` that goes on from the one above by `whole`, the same
/// lines laid out too wide to wrap. Rows not found there, as those of a table
/// laid out otherwise, stand as they are.
pub fn mark(rows: &mut [StyledLine], whole: &[StyledLine]) {
    let mut lines = whole.iter();
    let mut line = None;
    for row in rows {
        row.goes_on = line
            .as_mut()
            .and_then(|line: &mut Unwrapped<'_>| line.take(&row.text));
        if row.goes_on.is_some() {
            continue;
        }

        let mut ahead = lines.clone();
        let blank = row.text.is_empty();
        let mut alike = ahead.by_ref().filter(|line| line.text.is_empty() == blank);
        if let Some(begun) = alike.find_map(|line| Unwrapped::after(&line.text, &row.text)) {
            (line, lines) = (Some(begun), ahead);
        }
    }
}
