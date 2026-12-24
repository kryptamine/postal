//! The rules of a mail: level lines that part two blocks of words.

use std::{iter, ops::RangeInclusive};

use crate::{
    render::drawing::{Drawing, Run},
    render::frame_glyphs::{LEFT, LEVEL, RIGHT, UPRIGHT},
};

/// Drops every rule with no words between it and the edge of a frame,
/// another rule, or the mail's first or last row. Of two rules, the later goes.
pub fn drop_needless(drawing: &mut Drawing) {
    for row in 0..drawing.rows() {
        for run in drawing.runs(row) {
            let parts = |drawing: &Drawing| words_over(drawing, run) && words_under(drawing, run);
            if !rule(drawing, run) || words(drawing, row, span(drawing, run)) || parts(drawing) {
                continue;
            }

            for col in run.from..=run.to {
                let i = drawing.at(row, col);
                match drawing.arms(i) & UPRIGHT {
                    0 => drawing.erase(i),
                    side => drawing.redraw(i, side),
                }
            }
        }
    }
}

/// Joins a rule that runs from one side of a frame to the other to both.
pub fn join(drawing: &mut Drawing) {
    for row in 0..drawing.rows() {
        for run in drawing.runs(row) {
            let (Some(before), after) = (run.from.checked_sub(1), run.to + 1) else {
                continue;
            };

            let level = |col| drawing.arms(drawing.at(row, col)) == LEVEL;
            if after >= drawing.cols() || !(run.from..=run.to).all(level) {
                continue;
            }

            let sides =
                [(before, RIGHT), (after, LEFT)].map(|(col, arm)| (drawing.at(row, col), arm));
            if sides
                .iter()
                .all(|&(i, _)| drawing.arms(i) & UPRIGHT == UPRIGHT)
            {
                for (i, arm) in sides {
                    drawing.redraw(i, drawing.arms(i) | arm);
                }
            }
        }
    }
}

/// Ends in no corner, and no line crosses it or goes on right beside it:
/// such a line rules a table of data, whose cells may be empty.
fn rule(drawing: &Drawing, run: Run) -> bool {
    let arms = |col| drawing.arms(drawing.at(run.row, col));
    let beside = [run.from.checked_sub(1), Some(run.to + 1)];
    let ends = beside.into_iter().flatten();
    let alone = ends
        .filter(|&col| col < drawing.cols())
        .all(|col| arms(col) & LEVEL == 0);
    alone
        && (run.from..=run.to).all(|col| {
            let end = col == run.from || col == run.to;
            arms(col) == LEVEL || (end && arms(col) & UPRIGHT == UPRIGHT)
        })
}

/// The columns on both sides of `run` as far as the frame it stands in: a
/// short line under a title parts it from the button in the middle too.
fn span(drawing: &Drawing, run: Run) -> RangeInclusive<usize> {
    let side = |&col: &usize| drawing.arms(drawing.at(run.row, col)) & UPRIGHT != 0;
    let first = (0..run.from).rev().find(side).map_or(0, |col| col + 1);
    let last = (run.to + 1..drawing.cols())
        .find(side)
        .unwrap_or_else(|| drawing.cols());
    first..=last - 1
}

fn words(drawing: &Drawing, row: usize, mut cols: RangeInclusive<usize>) -> bool {
    cols.any(|col| drawing.content(drawing.at(row, col)))
}

fn words_over(drawing: &Drawing, run: Run) -> bool {
    let above = iter::successors(run.row.checked_sub(1), |row| row.checked_sub(1));
    first_met(drawing, run, above).is_some_and(|met| met == Met::Words)
}

fn words_under(drawing: &Drawing, run: Run) -> bool {
    match first_met(drawing, run, run.row + 1..drawing.rows()) {
        Some(Met::Words) => true,
        // The next rule goes in its own turn, and this one stays for both.
        Some(Met::Line(next)) => rule(drawing, next) && next.from >= run.from && next.to <= run.to,
        None => false,
    }
}

#[derive(PartialEq, Eq)]
enum Met {
    Words,
    Line(Run),
}

/// What `rows` show first in the columns of `run`.
fn first_met(drawing: &Drawing, run: Run, mut rows: impl Iterator<Item = usize>) -> Option<Met> {
    let span = span(drawing, run);
    rows.find_map(|row| {
        if words(drawing, row, span.clone()) {
            return Some(Met::Words);
        }

        let mut cols = run.from..=run.to;
        let line = cols.find(|&col| drawing.arms(drawing.at(row, col)) & LEVEL != 0)?;
        let runs = drawing.runs(row);
        let met = runs
            .into_iter()
            .find(|met| (met.from..=met.to).contains(&line))?;
        Some(Met::Line(met))
    })
}
