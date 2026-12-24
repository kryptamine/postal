use ratatui::layout::Rect;

use crate::ui::state::mode::Mode;

/// From this width the Preview sits right of the Message List, else below.
const SIDE_BY_SIDE: u16 = 84;
/// The Message List's share of the width beside the Preview, in percent.
const LIST_WIDTH: u32 = 35;
/// The Message List's share of the height above the Preview, in percent.
const LIST_HEIGHT: u32 = 45;
/// Columns between a pane's border and its text, each side.
pub const PADDING: u16 = 1;
/// Narrower, the Message List fills the body alone.
pub const MIN_LIST_WIDTH: u16 = 20;

/// Where the main screen's parts go: the panes, and the hint line on the
/// bottom row. Too narrow for a list, there is no Preview, so the list says
/// so on its own; while reading, the Preview takes the whole body.
pub struct Panes {
    pub list: Option<Rect>,
    pub preview: Option<Rect>,
    pub hint: Rect,
    /// Everything above the hint line.
    pub body: Rect,
}

/// Where a bordered pane's text goes: padded at the sides and not on top.
pub const fn text_area(pane: Rect) -> Rect {
    Rect {
        x: pane.x.saturating_add(1 + PADDING),
        y: pane.y.saturating_add(1),
        width: pane.width.saturating_sub(2 * (1 + PADDING)),
        height: pane.height.saturating_sub(2),
    }
}

pub fn split(area: Rect, mode: Mode) -> Panes {
    let body = Rect {
        height: area.height.saturating_sub(1),
        ..area
    };

    let hint = Rect {
        y: body.bottom(),
        height: area.height.min(1),
        ..area
    };

    let (list, preview) = match mode {
        Mode::List | Mode::Query | Mode::Menu => {
            let (list, preview) = panes(body);
            (Some(list), preview)
        }
        Mode::Reading | Mode::Draft | Mode::LocalDrafts | Mode::Queued | Mode::Settings => {
            (None, Some(body))
        }
    };

    Panes {
        list,
        preview,
        hint,
        body,
    }
}

fn panes(area: Rect) -> (Rect, Option<Rect>) {
    if area.width < MIN_LIST_WIDTH {
        return (area, None);
    }

    if area.width >= SIDE_BY_SIDE {
        let width = share(area.width, LIST_WIDTH);
        let preview = Rect {
            x: area.x + width,
            width: area.width - width,
            ..area
        };

        (Rect { width, ..area }, Some(preview))
    } else {
        let height = share(area.height, LIST_HEIGHT);
        let preview = Rect {
            y: area.y + height,
            height: area.height - height,
            ..area
        };

        (Rect { height, ..area }, Some(preview))
    }
}

fn share(length: u16, percent: u32) -> u16 {
    u16::try_from(u32::from(length) * percent / 100).unwrap_or(length)
}
