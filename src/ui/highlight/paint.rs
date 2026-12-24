use ratatui::buffer::Buffer;

use crate::ui::{
    highlight::{columns, passage::taken},
    scene::Scene,
};

/// Shows the Highlight over the mail already drawn in `buf`: the text its
/// copy takes, read off the cells there.
pub fn paint(buf: &mut Buffer, scene: &Scene<'_>) {
    let Some(highlight) = &scene.screen.highlight else {
        return;
    };

    let Some(shown) = scene.shown(&highlight.on) else {
        return;
    };

    let (text, screen) = (shown.text, usize::from(buf.area.width));
    for (y, at) in (text.y..text.bottom()).zip(0..) {
        let Some(row) = shown.window.row_at(at) else {
            continue;
        };

        let columns = columns(&shown.page, highlight.ends(), row);
        let first = usize::from(y) * screen + usize::from(text.x);
        let cells = first..first + usize::from(text.width);
        let Some(cells) = buf.content.get_mut(cells).filter(|_| !columns.is_empty()) else {
            continue;
        };

        let row = shown.page.row(row);
        let Some(taken) = taken(row.glyphs(cells), &columns) else {
            continue;
        };

        let mut column = taken.start;
        while let Some(glyph) = row.glyph(cells, column).filter(|_| column < taken.end) {
            let (text, columns) = (glyph.text, glyph.columns);
            column = columns.end;
            for cell in cells
                .get_mut(columns)
                .into_iter()
                .flatten()
                .filter(|_| text)
            {
                cell.set_style(scene.theme.highlight);
            }
        }
    }
}
