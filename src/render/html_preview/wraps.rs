use super::unwrapped::Unwrapped;
use crate::render::styled_line::StyledLine;

/// The most lines looked over for a row that is not where it should be.
const REACH: usize = 1000;

/// Marks each of `rows` that goes on from the one above by `whole`, the same
/// lines laid out too wide to wrap. Rows not found there, as those of a table
/// whose cells wrapped, stand as they are.
pub fn mark(rows: &mut [StyledLine], whole: &[StyledLine]) {
    let mut ahead = whole;
    let mut line: Option<Unwrapped<'_>> = None;
    let mut missed = 0;
    let mut rest = rows;
    while let Some((row, after)) = rest.split_first_mut() {
        row.goes_on = line.as_mut().and_then(|line| line.take(&row.text));
        if row.goes_on.is_none() {
            // Every line takes a row at least, so it is no further than this.
            let mut near = 0..=missed.min(REACH);
            let found = near.find_map(|skip| {
                let (begun, ahead) = begin(ahead.get(skip..)?, &row.text)?;
                (skip == 0 || follows(begun, ahead, after)).then_some((begun, ahead))
            });

            missed = if found.is_some() { 0 } else { missed + 1 };
            line = found.map(|(begun, _)| begun);
            ahead = found.map_or(ahead, |(_, ahead)| ahead);
        }

        rest = after;
    }
}

/// The first of `lines` past `row`, which it starts with, and those after it.
fn begin<'a>(lines: &'a [StyledLine], row: &str) -> Option<(Unwrapped<'a>, &'a [StyledLine])> {
    let (first, after) = lines.split_first()?;
    Some((Unwrapped::after(&first.text, row)?, after))
}

/// Whether the first of `rows` goes on with `line`, or starts the next of
/// `lines`: one row alone may be like a line far from it.
fn follows(mut line: Unwrapped<'_>, lines: &[StyledLine], rows: &[StyledLine]) -> bool {
    rows.first()
        .is_some_and(|row| line.take(&row.text).is_some() || begin(lines, &row.text).is_some())
}
