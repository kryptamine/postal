use crate::{
    render::cell_grid::CellGrid,
    render::icons::Icons,
    render::mail_colours::MailColours,
    render::mail_look::MailLook,
    render::marks::Marks,
    render::rendered_view,
    render::rgb::BLACK,
    render::styled_line::{Segment, StyledLine},
};

/// One look whatever the terminal, so the rows of two builds compare.
const LOOK: MailLook = MailLook {
    colours: MailColours::new(BLACK),
    icons: Icons::Plain,
};

/// The marks that change how a run of the rendered View looks.
const ROLES: [(Marks, &str); 9] = [
    (Marks::HEADING, "heading"),
    (Marks::MUTED, "muted"),
    (Marks::ALT, "alt"),
    (Marks::BORDER, "border"),
    (Marks::CODE, "code"),
    (Marks::STRONG, "bold"),
    (Marks::EMPHASIS, "italic"),
    (Marks::UNDERLINE, "underline"),
    (Marks::STRIKE, "strike"),
];

/// Whether `grid` fits, then each row of its rendered View; no rows when it
/// does not, as the Preview shows such a mail in the text View.
pub fn text(grid: &CellGrid) -> String {
    print(grid, |line| line.text)
}

/// As `text`, with each run that has a role as `[role role|run]`.
pub fn roles(grid: &CellGrid) -> String {
    print(grid, |line| {
        line.segments().map(|run| with_roles(&run)).collect()
    })
}

fn print(grid: &CellGrid, row: impl Fn(StyledLine) -> String) -> String {
    let lines = rendered_view::rows(grid, LOOK);
    let fits = if lines.is_some() { "fits" } else { "overflows" };
    let mut out = format!("{fits}\n");
    for line in lines.into_iter().flatten() {
        out.push_str(&row(line));
        out.push('\n');
    }

    out
}

fn with_roles(run: &Segment<'_>) -> String {
    let mut names: Vec<&str> = ROLES
        .iter()
        .filter(|&&(mark, _)| run.marks.has(mark))
        .map(|&(_, name)| name)
        .collect();
    // On a fill the text's colour only follows the fill.
    if run.paint.bg.is_some() {
        names.push("fill");
    } else if run.paint.fg.is_some() {
        names.push("accent");
    }

    if names.is_empty() {
        run.text.to_owned()
    } else {
        format!("[{}|{}]", names.join(" "), run.text)
    }
}
