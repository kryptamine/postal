use ratatui::{
    buffer::Buffer,
    layout::Rect,
    widgets::{Block, Clear, Widget},
};

use super::theme::Theme;

/// A box over `area`: cleared of what it covers, bordered, `title` on the
/// top border. A Block title would allocate on every frame.
pub fn titled_box(buf: &mut Buffer, area: Rect, title: &str, theme: &Theme) {
    Clear.render(area, buf);
    Block::bordered()
        .border_style(theme.border)
        .render(area, buf);
    let room = usize::from(area.width.saturating_sub(2));
    buf.set_stringn(area.x + 1, area.y, title, room, theme.title);
}
