use termlens::{Key, Screen, Terminal};

use super::escape;

/// The popup's rows inside its border, trimmed: the columns between the
/// corners of the box titled `Folders`. Empty until the whole box is drawn,
/// since a snapshot can land between the bytes of one frame.
pub fn picker(screen: &Screen) -> Vec<String> {
    titled(screen, "Folders")
}

/// As `picker`, while it picks the Folder to move Messages to.
pub fn mover(screen: &Screen) -> Vec<String> {
    titled(screen, "Move to")
}

/// As `picker`, while it picks Labels.
pub fn labeller(screen: &Screen) -> Vec<String> {
    titled(screen, "Labels")
}

fn titled(screen: &Screen, title: &str) -> Vec<String> {
    let title = format!("┌ {title}");
    let chars = |row: u16| screen.row_text(row).chars().collect::<Vec<_>>();
    let Some(top) = (0..screen.rows()).find(|&r| screen.row_text(r).contains(&title)) else {
        return Vec::new();
    };

    let corners = chars(top);
    // The Preview's title row starts with a corner of its own.
    let title: Vec<char> = title.chars().collect();
    let left = corners
        .windows(title.len())
        .position(|w| w == title)
        .unwrap();
    let Some(right) = corners[left..].iter().position(|&c| c == '┐') else {
        return Vec::new();
    };

    let right = left + right;
    let Some(bottom) = (top + 1..screen.rows()).find(|&r| chars(r).get(left) == Some(&'└'))
    else {
        return Vec::new();
    };

    (top + 1..bottom)
        .map(chars)
        .map(|row| {
            row[left + 1..right]
                .iter()
                .collect::<String>()
                .trim()
                .to_owned()
        })
        .collect()
}

/// The picker's Folder rows, each its label and its counts if shown,
/// the scrollbar left out; none while it says `no matches`, as before the
/// Folders are listed. The first two rows are the Query and the rule.
pub fn picked(screen: &Screen) -> Vec<String> {
    rows(picker(screen))
}

/// As `picked`, while the picker picks the Folder to move Messages to.
pub fn move_rows(screen: &Screen) -> Vec<String> {
    rows(mover(screen))
}

/// As `picked`, each Label after its tick, the dot of its colour left out.
pub fn label_rows(screen: &Screen) -> Vec<String> {
    let rows = rows(labeller(screen)).into_iter();
    rows.map(|row| row.replacen("● ", "", 1)).collect()
}

fn rows(popup: Vec<String>) -> Vec<String> {
    popup
        .into_iter()
        .skip(2)
        .filter(|row| !row.is_empty() && row != "no matches")
        // The last row is the popup's keys.
        .filter(|row| !row.ends_with("esc cancel") && !row.ends_with("esc close"))
        .map(|row| {
            let row = row.trim_end_matches('▐');
            row.split_whitespace().collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// The keys on the last row of the popup that moves Messages.
pub fn move_keys(screen: &Screen) -> String {
    mover(screen).pop().unwrap_or_default()
}

/// The keys on the last row of the popup that picks Labels.
pub fn label_keys(screen: &Screen) -> String {
    labeller(screen).pop().unwrap_or_default()
}

/// Whether the first picker row starting with `text` is drawn in reverse.
pub fn reversed(screen: &Screen, text: &str) -> bool {
    let rows = picker(screen);
    let Some(at) = rows.iter().position(|r| r.starts_with(text)) else {
        return false;
    };
    let top = (0..screen.rows())
        .find(|&r| screen.row_text(r).contains("┌ Folders"))
        .unwrap();
    let row = screen.row_text(top);
    let left = row.split("┌ Folders").next().unwrap().chars().count();
    let row = top + 1 + u16::try_from(at).unwrap();
    let col = u16::try_from(left + 2).unwrap();
    screen.cell(row, col).unwrap().style().reverse
}

/// Opens the Folder Picker until its row for a Folder reads `row`, as
/// `Inbox 2`, then closes it.
pub fn wait_picked(t: &mut Terminal, row: &str) {
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| picked(s).iter().any(|r| r == row))
        .unwrap();
    escape(t, |s| picker(s).is_empty());
}

/// Opens the picker, types `query` and shows the best match.
pub fn show(t: &mut Terminal, query: &str) {
    t.send(Key::Char('f')).unwrap();
    t.wait_until(|s| !picker(s).is_empty()).unwrap();
    t.send_str(query).unwrap();
    // A first start lists the Cache's Inbox alone until the server's list
    // comes, and Enter on no match does nothing. Settled, since mid-frame the
    // old rows can still stand under the new query.
    t.snapshot_after(|s| {
        picker(s).first().is_some_and(|q| q.ends_with(query)) && !picked(s).is_empty()
    })
    .unwrap();
    t.send(Key::Enter).unwrap();
}

/// As `show`, until the Folder's title reads `title` and the Preview `body`.
pub fn show_until(t: &mut Terminal, query: &str, title: &str, body: &str) {
    show(t, query);
    t.wait_until(|s| s.row_text(0).contains(title) && s.contains(body))
        .unwrap();
}
