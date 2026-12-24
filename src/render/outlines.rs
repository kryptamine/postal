use crate::{
    render::cell_grid::{self, CellGrid},
    render::corners,
    render::drawing::Drawing,
    render::icons::Icons,
    render::region::{self, Page, Region},
    render::rgb::Rgb,
    render::room::Room,
    render::rules,
    render::stacked_frames,
};

/// What becomes of the fill under a cell.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outline {
    /// It stays as the mail gave it.
    Fill,
    /// It goes, and the terminal's background shows.
    Bare,
    /// It goes, and this piece of the frame round its region is drawn, in
    /// the fill's colour: a frame moved off text lies on cells with no fill.
    Line(&'static str, Rgb),
    /// It stays, and this half circle in its colour rounds a button's end.
    Cap(&'static str),
}

/// `grid` with its frames drawn: a section's fill gives way to one in its
/// colour, so text sits on the terminal's own background (ADR 0006). With Nerd
/// Font `icons`, a rounded button's fill ends in half circles.
pub fn of(grid: &CellGrid, icons: Icons) -> Drawing {
    let mut page = Page::of(grid);
    let mut room = Room::new(grid);
    let outlines = framed(grid, &page, &mut room);
    let made = room.made(grid, &mut page);
    let outlines = made
        .as_ref()
        .map_or(outlines, |grid| framed(grid, &page, &mut Room::new(grid)));
    let mut drawing = Drawing {
        grid: made.unwrap_or_else(|| grid.clone()),
        outlines,
    };

    stacked_frames::join(&mut drawing);
    rules::drop_needless(&mut drawing);
    rules::join(&mut drawing);
    corners::alike(&mut drawing);
    if matches!(icons, Icons::Nerd) {
        cap_buttons(&mut drawing);
    }

    drawing
}

/// What becomes of each cell's fill; what the frames lack goes to `room`.
fn framed(grid: &CellGrid, page: &Page, room: &mut Room) -> Vec<Outline> {
    let cells = grid.cells();
    let mut out = vec![Outline::Fill; cells.len()];
    let mut seen = vec![false; cells.len()];
    let fills: Vec<Option<Rgb>> = cells
        .iter()
        .map(|cell| region::fill(cell, page.colour))
        .collect();
    for start in 0..cells.len() {
        let Some(colour) = fills[start].filter(|_| !seen[start]) else {
            continue;
        };

        let members = touching(&fills, grid.cols(), start, &mut seen);
        let region = Region::new(grid, &members, colour);
        let is_page = region.page(page);
        if !is_page && !region.boxed() {
            continue;
        }

        for &i in &members {
            out[i] = Outline::Bare;
        }

        if is_page || region.bordered() || region.empty() {
            continue;
        }

        let claimed = |i: usize| match out[i] {
            // The cells of a section not framed yet, or of a control.
            Outline::Fill => fills[i].is_some() || region::dark(&cells[i]),
            Outline::Bare => false,
            Outline::Line(..) | Outline::Cap(_) => true,
        };

        for (i, glyph) in region.frame(claimed, room) {
            out[i] = Outline::Line(glyph, colour);
        }
    }

    out
}

fn cap_buttons(drawing: &mut Drawing) {
    for (outline, cell) in drawing.outlines.iter_mut().zip(drawing.grid.cells()) {
        match (
            *outline,
            cell.has(cell_grid::CAP_LEFT),
            cell.has(cell_grid::CAP_RIGHT),
        ) {
            (Outline::Fill, true, _) => *outline = Outline::Cap("\u{e0b6}"),
            (Outline::Fill, _, true) => *outline = Outline::Cap("\u{e0b4}"),
            _ => {}
        }
    }
}

/// The cells joined to `start` through cells of its fill, marked `seen`.
fn touching(fills: &[Option<Rgb>], cols: u16, start: usize, seen: &mut [bool]) -> Vec<usize> {
    let cols = usize::from(cols.max(1));
    let colour = fills[start];
    let mut members = vec![start];
    seen[start] = true;
    let mut next = 0;
    while let Some(&i) = members.get(next) {
        next += 1;
        let col = i % cols;
        let around = [
            i.checked_sub(cols),
            Some(i + cols).filter(|&below| below < fills.len()),
            (col > 0).then(|| i - 1),
            (col + 1 < cols).then(|| i + 1),
        ];

        for n in around.into_iter().flatten() {
            if !seen[n] && fills[n] == colour {
                seen[n] = true;
                members.push(n);
            }
        }
    }

    members
}
