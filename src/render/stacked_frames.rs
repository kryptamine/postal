//! Frames one right under the other: a card built of a header, a body and a
//! footer box is one card.

use crate::{
    render::drawing::{Drawing, Run},
    render::frame_glyphs::{DOWN, LEFT, LEVEL, RIGHT, UP, UPRIGHT},
};

/// The widest two frames differ at a side and still are one card.
const APART: usize = 1;

/// Gives a frame and the one right under it the same columns and one edge.
pub fn join(drawing: &mut Drawing) {
    let mut row = 0;
    while row + 1 < drawing.rows() {
        let shared = aligned(drawing, row);
        if shared.is_empty() || !folds(drawing, row, &shared) {
            row += 1;
            continue;
        }

        fold(drawing, row, &shared);
        // The edge sets the two apart without the blank rows they pad
        // themselves with, as at the ends of a frame.
        while row + 1 < drawing.rows() && drawing.spacer(row + 1) {
            drawing.remove_row(row + 1);
        }

        while row > 0 && drawing.spacer(row - 1) {
            row -= 1;
            drawing.remove_row(row);
        }
    }
}

/// The bottom edges in `row` with a top edge right under them, once both
/// have the same columns.
fn aligned(drawing: &mut Drawing, row: usize) -> Vec<Run> {
    let mut shared = Vec::new();
    for under in drawing.edges(row + 1, DOWN) {
        let near = |over: &Run| {
            over.from.abs_diff(under.from) <= APART && over.to.abs_diff(under.to) <= APART
        };

        let Some(over) = drawing.edges(row, UP).into_iter().find(near) else {
            continue;
        };

        let (from, to) = (over.from.min(under.from), over.to.max(under.to));
        let moves: Option<Vec<Move>> = [
            (over, over.from, from),
            (over, over.to, to),
            (under, under.from, from),
            (under, under.to, to),
        ]
        .into_iter()
        .filter(|(_, side, to)| side != to)
        .map(|(edge, side, to)| {
            let way = if edge == over { UP } else { DOWN };
            Move::planned(drawing, drawing.side(edge.row, side, way)?, side, to)
        })
        .collect();
        if let Some(moves) = moves {
            for step in &moves {
                step.make(drawing);
            }

            shared.push(Run { row, from, to });
        }
    }

    shared
}

/// The side of a frame, let out by a column.
struct Move {
    side: Vec<usize>,
    left: bool,
}

impl Move {
    /// `None` where something stands in the column it would move to.
    fn planned(drawing: &Drawing, side: Vec<usize>, from: usize, to: usize) -> Option<Self> {
        let step = Self {
            side,
            left: to < from,
        };

        let outward = if step.left { LEFT } else { RIGHT };
        let clear = step.side.iter().all(|&i| {
            let beyond = step.beyond(i);
            drawing.arms(i) & outward == 0
                && (drawing.blank(beyond) || (drawing.shows(i) && drawing.shows(beyond)))
        });
        clear.then_some(step)
    }

    const fn beyond(&self, i: usize) -> usize {
        if self.left { i - 1 } else { i + 1 }
    }

    fn make(&self, drawing: &mut Drawing) {
        for &i in &self.side {
            let arms = drawing.arms(i);
            if arms == 0 {
                continue;
            }

            drawing.copy(i, self.beyond(i));
            if arms & LEVEL == 0 {
                drawing.erase(i);
            } else {
                drawing.redraw(i, LEVEL);
            }
        }
    }
}

/// Outside the `shared` edges nothing of the two rows stands in one place
/// but the sides of frames that run through both.
fn folds(drawing: &Drawing, row: usize, shared: &[Run]) -> bool {
    outside(drawing, shared).into_iter().all(|col| {
        let [over, under] = [row, row + 1].map(|row| drawing.at(row, col));
        let through = drawing.arms(over) == UPRIGHT && drawing.arms(under) == UPRIGHT;
        through || drawing.blank(over) || drawing.blank(under)
    })
}

fn fold(drawing: &mut Drawing, row: usize, shared: &[Run]) {
    for col in outside(drawing, shared) {
        let [over, under] = [row, row + 1].map(|row| drawing.at(row, col));
        if drawing.blank(over) {
            drawing.move_cell(under, over);
        }
    }

    for run in shared {
        for col in run.from..=run.to {
            let [over, under] = [row, row + 1].map(|row| drawing.at(row, col));
            drawing.redraw(over, drawing.arms(over) | drawing.arms(under));
        }
    }

    drawing.remove_row(row + 1);
}

fn outside(drawing: &Drawing, shared: &[Run]) -> Vec<usize> {
    let within = |col: &usize| shared.iter().any(|run| (run.from..=run.to).contains(col));
    (0..drawing.cols()).filter(|col| !within(col)).collect()
}
