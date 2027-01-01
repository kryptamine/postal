use std::fmt::Write;

use ratatui::{
    buffer::Buffer,
    layout::{Position, Rect},
    style::Style,
    widgets::StatefulWidget,
};
use unicode_width::UnicodeWidthStr;

use crate::{
    domain::counts::Counts,
    domain::shown::Shown,
    render::stack_str::StackStr,
    ui::frame::theme::Theme,
    ui::popup::folder_picker::{FolderPicker, Purpose, Row},
    ui::popup::hit::Hit,
    ui::popup::key_row::{self, KeyHint},
    ui::popup::query_box::{self, QueryBox, Shape},
    ui::widgets::centred::centred,
    ui::widgets::truncate,
};

const TITLE: &str = " Folders ";
const MOVING: &str = " Move to ";
const SHAPE: Shape = Shape {
    width: 48,
    footer: 2,
};

/// The Folder Picker centred over `area`: the Query, a rule, then a row per
/// Folder, counts right-aligned, scrolled to keep the selected row in view,
/// and the keys. Its state is where the terminal's cursor goes: after the Query.
pub struct PickerPopup<'a> {
    pub theme: &'a Theme,
    pub picker: &'a FolderPicker,
}

impl StatefulWidget for PickerPopup<'_> {
    type State = Option<Position>;

    fn render(self, area: Rect, buf: &mut Buffer, cursor: &mut Option<Position>) {
        let popup = popup(area, self.picker);
        let shared = QueryBox {
            theme: self.theme,
            popup,
            shape: SHAPE,
        };

        *cursor = shared.draw(buf, title(self.picker), self.picker.list.query());
        if let Some(row) = query_box::footer(popup, SHAPE) {
            key_row::draw(buf, row, self.theme, &keys(self.picker));
        }

        if self.picker.list.hits().is_empty() {
            return centred("no matches", query_box::list(popup, SHAPE), buf);
        }

        let at = (self.picker.list.top(), self.picker.selected());
        let rows = self.picker.rows();
        shared.draw_rows(buf, at, rows, |buf, place, style, row| match row {
            Row::Folder(folder) => self.folder(buf, place, folder, style),
            Row::Heading(address) => {
                truncate::draw(buf, place, address, self.theme.title);
            }
        });
    }
}

impl PickerPopup<'_> {
    /// One Folder in `row`: its icon and label, then its Unread count over
    /// its total, or the total alone, muted, when nothing is Unread.
    fn folder(&self, buf: &mut Buffer, row: Rect, folder: &Shown, style: Style) {
        let mut count = StackStr::<48>::new();
        let mut count_style = style;
        if let Some(Counts { unread, total }) = folder.counts() {
            if unread > 0 {
                write!(count, "{unread} / {total}").ok();
            } else {
                write!(count, "{total}").ok();
                count_style = style.patch(self.theme.muted);
            }
        }

        let count_width = u16::try_from(count.as_str().width()).unwrap_or(0);
        let label = Rect {
            width: row.width.saturating_sub(count_width + 1),
            ..row
        };

        let icon = self.theme.icons.folder(folder);
        let label = icon.map_or(label, |icon| after_icon(buf, label, icon, style));
        truncate::draw(buf, label, folder.label(), style);
        let count_x = row.right().saturating_sub(count_width);
        buf.set_stringn(
            count_x,
            row.y,
            count.as_str(),
            count_width.into(),
            count_style,
        );
    }
}

/// Draws `icon` and a gap at the start of `label`; returns what is left.
fn after_icon(buf: &mut Buffer, label: Rect, icon: &str, style: Style) -> Rect {
    let (x, _) = buf.set_stringn(label.x, label.y, icon, label.width.into(), style);
    let x = x.saturating_add(1).min(label.right());
    Rect {
        x,
        width: label.right() - x,
        ..label
    }
}

/// What the keys do now; `Enter` nothing while no Folder matches.
fn keys(picker: &FolderPicker) -> [KeyHint<'static>; 2] {
    let (enter, esc) = match picker.purpose() {
        Purpose::Show => ("open", "close"),
        Purpose::MoveTo(_) => ("move here", "cancel"),
    };

    [
        ("enter", picker.chosen().map(|_| enter)),
        ("esc", Some(esc)),
    ]
}

const fn title(picker: &FolderPicker) -> &'static str {
    match picker.purpose() {
        Purpose::Show => TITLE,
        Purpose::MoveTo(_) => MOVING,
    }
}

pub fn popup(area: Rect, picker: &FolderPicker) -> Rect {
    query_box::popup(area, SHAPE, picker.rows().count())
}

pub fn fitting(area: Rect, picker: &FolderPicker) -> usize {
    query_box::fitting(area, SHAPE, picker.rows().count())
}

/// What of the popup over `area` is at `at`; `None` beside its Folders.
pub fn hit(area: Rect, picker: &FolderPicker, at: Position) -> Option<Hit> {
    let rows = (picker.list.top(), picker.rows().count());
    let row = query_box::row_at(area, SHAPE, rows, at)?;
    match picker.rows().nth(row)? {
        Row::Folder(folder) => Some(Hit::Folder(folder.clone())),
        Row::Heading(_) => None,
    }
}
