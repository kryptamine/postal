//! A Message's attachments, from its `BODYSTRUCTURE`: a marker on its card,
//! and a line naming each under the header of the Preview, the Thread, the
//! pager and the editor's file; each fetched on demand, to open or save.

use crate::support;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use support::{
    ahead,
    browser::{Browser, OPENER},
    escape,
    fake_body::FakeBody,
    fake_imap::{FIRST_UID, FakeImap, FakeMessage, Outage, Stall},
    home::Home,
    picker::show_until,
    quit,
    search::wait_selected,
    wait_for,
};
use termlens::{Key, Screen, Terminal};

const MARKER: &str = "+";

fn postal(home: &Home, cols: u16) -> Terminal {
    home.terminal()
        .size(cols, 30)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn message(sender: &'static str, subject: &str, day: u32, body: FakeBody) -> FakeMessage {
    FakeMessage::new(sender, subject, &format!("2024-11-{day:02}T09:00:00Z")).body(body)
}

fn rows(home: &Home, filter: &str) -> i64 {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let count = format!("SELECT count(*) FROM message WHERE {filter}");
    cache.query_row(&count, [], |row| row.get(0)).unwrap()
}

fn mixed(parts: Vec<FakeBody>) -> FakeBody {
    let mut all = vec![FakeBody::plain("See the files.")];
    all.extend(parts);
    FakeBody::multipart("mixed", all)
}

/// A PDF of 57,000 octets named by its disposition, and a photo of 6
/// named only by its `Content-Type`.
fn contract() -> FakeBody {
    mixed(vec![
        FakeBody::file("application", "pdf")
            .lines(1000)
            .disposition_param("filename", "report.pdf"),
        FakeBody::file("image", "jpeg")
            .undisposed()
            .type_param("name", "photo.jpg"),
    ])
}

/// The marker at the end of the subject's row on the card of `sender`;
/// `None` when no card names it.
fn marker(screen: &Screen, sender: &str) -> Option<String> {
    let row = (0..screen.rows()).find(|&row| {
        let text = screen.row_text(row);
        text.get(..text.len().min(40))
            .is_some_and(|left| left.contains(sender))
    })?;
    let border = (1..screen.cols()).find(|&col| {
        screen
            .cell(row + 1, col)
            .is_some_and(|cell| cell.contents() == "│")
    })?;
    Some(
        screen
            .cell(row + 1, border - 2)?
            .contents()
            .trim()
            .to_owned(),
    )
}

fn shown(screen: &Screen, text: &str) -> bool {
    screen.contains(text) && screen.contains("See the files.")
}

/// Whether the Preview shows the body, which the Snippet in the list
/// comes before.
fn body_shown(screen: &Screen) -> bool {
    let rule = (0..screen.rows()).find(|&row| screen.row_text(row).contains('├'));
    rule.is_some_and(|row| screen.row_text(row + 1).contains("See the files."))
}

#[test]
fn a_message_with_attachments_is_marked_and_lists_them_under_the_header() {
    let server = FakeImap::start(vec![
        message("Bob", "Lunch", 17, FakeBody::plain("Noon?")),
        message("Ada", "Contract", 18, contract()),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    let listed = "report.pdf 56 KB · photo.jpg 6 B";
    let screen = t.snapshot_after(|s| shown(s, listed)).unwrap();
    assert_eq!(marker(&screen, "Ada").as_deref(), Some(MARKER), "{screen}");
    assert_eq!(marker(&screen, "Bob").as_deref(), Some(""), "{screen}");

    t.send(Key::Enter).unwrap();
    t.wait_until(|s| shown(s, listed) && s.contains(" 1/1 "))
        .unwrap();
    quit(t);
}

#[test]
fn without_an_avatar_the_marker_stands_left_of_the_subject() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 100);
    let screen = t.snapshot_after(|s| shown(s, "report.pdf")).unwrap();
    quit(t);
    let row = support::card::row_of(&screen, "Ada").unwrap();
    assert_eq!(
        screen.cell(row + 1, 2).unwrap().contents(),
        MARKER,
        "{screen}"
    );
}

// A Thread is marked for a file any of its Messages carries, one in
// another Folder too.
// A size of 1024 KB once rounded reads as megabytes, and megabytes round
// to the nearest tenth, up from 2.15 MB.
#[test]
fn a_size_past_a_thousand_kilobytes_reads_in_tenths_of_a_megabyte() {
    // 1,048,572 octets, 1024 KB rounded, and 2,264,895, 2.16 MB.
    let files = mixed(vec![
        FakeBody::file("application", "zip")
            .lines(18_396)
            .disposition_param("filename", "logs.zip"),
        FakeBody::file("video", "mp4")
            .lines(39_735)
            .disposition_param("filename", "demo.mp4"),
    ]);
    let server = FakeImap::start(vec![message("Ada", "Files", 18, files)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "logs.zip 1.0 MB · demo.mp4 2.2 MB"))
        .unwrap();
    quit(t);
}

#[test]
fn a_file_in_another_folder_marks_the_thread() {
    let server = FakeImap::start(vec![
        message("Bob", "Lunch", 17, FakeBody::plain("Noon?")),
        message(
            "Ada",
            "Contract",
            18,
            FakeBody::plain("Draft attached soon"),
        )
        .in_thread(0),
    ]);
    let filed = message("Ada", "Re: Contract", 16, contract()).in_thread(0);
    server.add_folder("Archive", &[], vec![filed]);
    server.add_all_mail("[Gmail]/All Mail");
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Draft attached soon")).unwrap();
    assert_eq!(marker(&t.screen(), "Ada").as_deref(), Some(""));
    // Reading the Thread brings its Message in Archive through All Mail.
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| s.row_text(0).contains(" 2/2 ")).unwrap();
    t.send(Key::Char('q')).unwrap();
    let screen = t
        .snapshot_after(|s| marker(s, "Ada").as_deref() == Some(MARKER))
        .unwrap();
    assert_eq!(marker(&screen, "Bob").as_deref(), Some(""), "{screen}");
    quit(t);
}

// Names outside ASCII come as RFC 2231 parameters, whole or in numbered
// segments, or as RFC 2047 encoded words; the RFC 2231 one wins. Only the
// first segment names a charset, so quotes in a later one are kept.
#[test]
fn an_encoded_file_name_is_shown_decoded() {
    let names = mixed(vec![
        FakeBody::file("application", "pdf")
            .disposition_param("filename", "otchet.pdf")
            .disposition_param("filename*", "utf-8''%D0%BE%D1%82%D1%87%D1%91%D1%82.pdf"),
        FakeBody::file("text", "csv")
            .disposition_param("filename*0*", "utf-8''%E2%82%AC%20rates")
            .disposition_param("filename*1", " for 'Q1' and 'Q2'.csv"),
        FakeBody::file("image", "png")
            .disposition_param("filename", "=?UTF-8?B?0L/Qu9Cw0L0ucG5n?="),
    ]);
    let server = FakeImap::start(vec![message("Ada", "Names", 18, names)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| {
        shown(
            s,
            "отчёт.pdf 6 B · € rates for 'Q1' and 'Q2'.csv 6 B · план.png 6 B",
        )
    })
    .unwrap();
    quit(t);
}

// A Message forwarded as an attachment often has no file name: its own
// subject names it.
#[test]
fn a_forwarded_message_is_listed_by_its_subject() {
    let forwarded = "From: Bob <bob@example.com>\r\nSubject: Q3 figures\r\n\r\nThe numbers.\r\n";
    let body = mixed(vec![FakeBody::forwarded(forwarded)]);
    let server = FakeImap::start(vec![message("Ada", "Fwd", 18, body)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "Q3 figures")).unwrap();
    quit(t);
}

// A text file sent with the Message is listed, never read as its body nor
// downloaded with it.
#[test]
fn an_attached_text_file_stays_out_of_the_body() {
    let body = mixed(vec![
        FakeBody::text("plain", "7bit", "Words of the file")
            .attached()
            .disposition_param("filename", "notes.txt"),
    ]);
    let server = FakeImap::start(vec![message("Ada", "Notes", 18, body)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    let screen = t
        .snapshot_after(|s| body_shown(s) && s.contains("notes.txt"))
        .unwrap();
    quit(t);
    assert!(!screen.contains("Words of the file"), "{screen}");
    let commands = server.commands();
    assert!(!commands.iter().any(|c| c.contains("[2]")), "{commands:#?}");
}

// An image the HTML shows by `cid:` is part of the text, not a file sent
// with it, though it has a file name.
#[test]
fn an_inline_image_is_not_listed() {
    let html = "<p>Our logo:</p><img src=\"cid:logo\">";
    let related = FakeBody::multipart(
        "related",
        vec![
            FakeBody::text("html", "7bit", html),
            FakeBody::file("image", "png")
                .disposition_param("filename", "logo.png")
                .inline("logo"),
        ],
    );
    let server = FakeImap::start(vec![message("Ada", "Logo", 18, related)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    let screen = t.snapshot_after(|s| s.contains("Our logo")).unwrap();
    quit(t);
    assert!(!screen.contains("logo.png"), "{screen}");
    assert_eq!(marker(&screen, "Ada").as_deref(), Some(""), "{screen}");
}

// What does not fit the line is counted, never cut mid-name.
#[test]
fn a_line_too_narrow_for_every_attachment_counts_the_rest() {
    let names = [
        "file-1.pdf",
        "file-2.pdf",
        "file-3.pdf",
        "file-4.pdf",
        "file-5.pdf",
        "file-6.pdf",
    ];
    let files = names
        .iter()
        .map(|name| FakeBody::file("application", "pdf").disposition_param("filename", name))
        .collect();
    let server = FakeImap::start(vec![message("Ada", "Files", 18, mixed(files))]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 80);
    let listed = "file-1.pdf 6 B · file-2.pdf 6 B · file-3.pdf 6 B · +3 more";
    let screen = t.snapshot_after(|s| shown(s, listed)).unwrap();
    assert!(!screen.contains("file-4"), "{screen}");
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("+4 more (d, f, g, h)"))
        .unwrap();
    escape(&mut t, |s| !s.contains("more ("));
    quit(t);
}

// Files that fill the line to its last column all show; one column less,
// or the room their hint labels take, and the last is counted instead.
#[test]
fn attachments_that_just_fit_the_line_all_show() {
    let names = ["aaaaaaaaaaaaa.pdf", "bbbbbbbbbbbbb.pdf", "cccccccccccc.pdf"];
    let files = names
        .iter()
        .map(|name| FakeBody::file("application", "pdf").disposition_param("filename", name))
        .collect();
    let server = FakeImap::start(vec![message("Ada", "Files", 18, mixed(files))]);
    let home = Home::for_server(&server);
    // At 80 columns the line has 68, as many as the three take.
    let all = "aaaaaaaaaaaaa.pdf 6 B · bbbbbbbbbbbbb.pdf 6 B · cccccccccccc.pdf 6 B │";
    let mut t = postal(&home, 80);
    t.wait_until(|s| shown(s, all)).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a aaaaaaaaaaaaa.pdf 6 B · s bbbbbbbbbbbbb.pdf 6 B · +1 more (d)"))
        .unwrap();
    escape(&mut t, |s| shown(s, all));
    quit(t);

    let mut t = postal(&home, 79);
    t.wait_until(|s| shown(s, "aaaaaaaaaaaaa.pdf 6 B · bbbbbbbbbbbbb.pdf 6 B · +1 more"))
        .unwrap();
    quit(t);
}

// A lone name too long for the line is cut inside the border, moved right by
// its hint label too.
#[test]
fn a_lone_name_too_long_is_cut_at_the_end_of_the_line() {
    let name = format!("{}.pdf", "long".repeat(30));
    let file = FakeBody::file("application", "pdf").disposition_param("filename", &name);
    let server = FakeImap::start(vec![message("Ada", "Files", 18, mixed(vec![file]))]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 80);
    let row = |s: &Screen| {
        let mut rows = (0..s.rows()).map(|row| s.row_text(row));
        rows.find(|row| row.contains("longlong"))
    };
    let plain = row(&t.snapshot_after(|s| shown(s, "longlong")).unwrap()).unwrap();
    assert!(plain.ends_with(" │"), "{plain}");
    t.send(Key::Char('a')).unwrap();
    let hinted = |s: &Screen| s.contains(" a longlong");
    let labelled = row(&t.snapshot_after(hinted).unwrap()).unwrap();
    assert!(labelled.ends_with(" │"), "{labelled}");
    escape(&mut t, |s| row(s).as_ref() == Some(&plain));
    quit(t);
}

/// What `$PAGER` read after `|`, then what `$EDITOR` was handed after `E`,
/// of the contract.
fn handed_out() -> (String, String) {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let dir = tempfile::tempdir().unwrap();
    let (paged_file, edited_file) = (dir.path().join("paged"), dir.path().join("edited"));
    // Each holds the screen until the test answers on the terminal.
    let hold = "printf done; read answer < /dev/tty";
    let pager = format!("cat > '{}'; {hold}", paged_file.display());
    let editor = format!("sh -c 'cp \"$1\" {}; {hold}' sh", edited_file.display());
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("NO_COLOR", "1")
        .env("PAGER", Path::new(&pager))
        .env("EDITOR", Path::new(&editor))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(body_shown).unwrap();
    for key in ['|', 'E'] {
        t.wait_until(|s| s.alternate_screen() && shown(s, "report.pdf"))
            .unwrap();
        t.send(Key::Char(key)).unwrap();
        t.wait_until(|s| !s.alternate_screen() && s.contains("done"))
            .unwrap();
        t.send(Key::Enter).unwrap();
    }

    t.wait_until(|s| s.alternate_screen() && shown(s, "report.pdf"))
        .unwrap();
    quit(t);
    (
        fs::read_to_string(paged_file).unwrap(),
        fs::read_to_string(edited_file).unwrap(),
    )
}

// The pager and the editor show what the Preview's header does, so a
// Message read there is not taken for one with nothing attached.
#[test]
fn the_pager_and_the_editor_list_the_attachments_after_the_header() {
    let (paged, edited) = handed_out();
    let paged = paged.replace("\x1b[1m", "").replace("\x1b[0m", "");
    let listed = "report.pdf 56 KB · photo.jpg 6 B";
    let header = format!("Subject Contract\n{MARKER}       {listed}\n\n");
    assert!(paged.contains(&header), "{paged}");
    let header = format!("Subject: Contract\nAttachments: {listed}\n\n");
    assert!(edited.contains(&header), "{edited}");
}

fn cached_sizes(home: &Home) -> Vec<i64> {
    let cache = rusqlite::Connection::open(home.cache_path()).unwrap();
    let mut statement = cache.prepare("SELECT length(raw) FROM body").unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

// A large attachment would slow the Preview and push bodies out of the
// Cache's LRU: only the header and the text come, nested as sent.
#[test]
fn the_preview_fetches_the_text_and_never_the_attachments() {
    let alternative = FakeBody::multipart(
        "alternative",
        vec![
            FakeBody::plain("See the files."),
            FakeBody::text("html", "7bit", "<p>See the <b>files</b>.</p>"),
        ],
    );
    let body = FakeBody::multipart(
        "mixed",
        vec![
            alternative,
            FakeBody::file("application", "pdf")
                .lines(1000)
                .disposition_param("filename", "report.pdf"),
        ],
    );
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, body)]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    wait_for(|| !cached_sizes(&home).is_empty());
    quit(t);

    let commands = server.commands();
    assert!(
        !commands
            .iter()
            .any(|c| c.contains("BODY.PEEK[]") || c.contains("BODY.PEEK[2]")),
        "{commands:#?}"
    );
    assert!(cached_sizes(&home)[0] < 1000, "{:?}", cached_sizes(&home));
}

/// The contract's photo as sent, `AAECAwQF`, decoded.
const PHOTO: [u8; 6] = [0, 1, 2, 3, 4, 5];

// Save writes the picked part decoded, and never over a file the download
// directory has: the taken name gets a number. `$XDG_DOWNLOAD_DIR` wins
// over the directory `user-dirs.dirs` names.
#[test]
fn save_writes_the_picked_attachment_beside_a_file_of_its_name() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let downloads = tempfile::tempdir().unwrap();
    fs::write(downloads.path().join("photo.jpg"), "older").unwrap();
    let named = tempfile::tempdir().unwrap();
    let line = format!("XDG_DOWNLOAD_DIR=\"{}\"\n", named.path().display());
    fs::write(home.xdg_config_home().join("user-dirs.dirs"), line).unwrap();
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("XDG_DOWNLOAD_DIR", downloads.path())
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf 56 KB · s photo.jpg 6 B"))
        .unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("saved to") && !s.contains("s photo.jpg"))
        .unwrap();
    quit(t);

    let saved = fs::read(downloads.path().join("photo (1).jpg")).unwrap();
    assert_eq!(saved, PHOTO);
    let older = fs::read_to_string(downloads.path().join("photo.jpg")).unwrap();
    assert_eq!(older, "older");
    assert_eq!(fs::read_dir(named.path()).unwrap().count(), 0);
    let commands = server.commands();
    assert!(
        commands.iter().any(|c| c.ends_with("(UID BODY.PEEK[3])")),
        "{commands:#?}"
    );
}

// Only a taken name tries the next number: a directory refusing every
// name ends the Save with the reason, rather than numbering for ever.
#[test]
fn a_save_the_download_directory_refuses_says_why() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let downloads = tempfile::tempdir().unwrap();
    fs::set_permissions(downloads.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("XDG_DOWNLOAD_DIR", downloads.path())
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("s photo.jpg")).unwrap();
    t.send(Key::Char('s')).unwrap();
    let refused = t.wait_until(|s| s.contains("Permission denied"));
    fs::set_permissions(downloads.path(), fs::Permissions::from_mode(0o700)).unwrap();
    refused.unwrap();
    quit(t);
}

fn save_photo_on_desktop(home_dir: &Path, user_dirs: &str) {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    fs::write(home.xdg_config_home().join("user-dirs.dirs"), user_dirs).unwrap();
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("HOME", home_dir)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("s photo.jpg")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("saved to")).unwrap();
    quit(t);
}

// A desktop names its download directory in `user-dirs.dirs`, localised,
// and exports no variable: Save goes there, not to a `~/Downloads` of its own.
#[test]
fn save_goes_to_the_download_directory_user_dirs_names() {
    let home_dir = tempfile::tempdir().unwrap();
    fs::create_dir(home_dir.path().join("Загрузки")).unwrap();
    save_photo_on_desktop(
        home_dir.path(),
        "# written by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Рабочий стол\"\nXDG_DOWNLOAD_DIR=\"$HOME/Загрузки\"\n",
    );

    let saved = fs::read(home_dir.path().join("Загрузки/photo.jpg")).unwrap();
    assert_eq!(saved, PHOTO);
    assert!(!home_dir.path().join("Downloads").exists());
}

// The format allows an absolute path too, its specials escaped.
#[test]
fn save_goes_to_an_absolute_download_directory_user_dirs_names() {
    let home_dir = tempfile::tempdir().unwrap();
    let downloads = tempfile::tempdir().unwrap();
    let named = downloads.path().join("a \"b\"");
    fs::create_dir(&named).unwrap();
    let line = format!(
        "XDG_DOWNLOAD_DIR=\"{}/a \\\"b\\\"\"\n",
        downloads.path().display()
    );
    save_photo_on_desktop(home_dir.path(), &line);

    assert_eq!(fs::read(named.join("photo.jpg")).unwrap(), PHOTO);
    assert!(!home_dir.path().join("Downloads").exists());
}

// Open writes the part where the cache keeps opened ones and hands it to
// the desktop's opener, here a stub on `PATH`; what an earlier run opened
// is gone once the TUI starts.
#[test]
fn open_hands_the_attachment_at_the_cursor_to_the_opener() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let opened = home.xdg_cache_home().join("postal/attachments");
    fs::create_dir_all(&opened).unwrap();
    fs::write(opened.join("earlier.txt"), "earlier").unwrap();
    let stubs = tempfile::tempdir().unwrap();
    let record = stubs.path().join("handed");
    let script = format!("#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n", record.display());
    for opener in ["open", "xdg-open"] {
        let path = stubs.path().join(opener);
        fs::write(&path, &script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    let mut t = home
        .terminal()
        .size(120, 30)
        .env("PATH", ahead(stubs.path()))
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    assert!(!opened.join("earlier.txt").exists());
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| shown(s, "report.pdf") && s.contains(" 1/1 "))
        .unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("handed report.pdf to its app"))
        .unwrap();
    wait_for(|| record.exists());
    quit(t);

    let handed = PathBuf::from(fs::read_to_string(&record).unwrap());
    assert_eq!(handed, opened.join("report.pdf"));
    // A thousand lines of `A`s, 57 zero octets each.
    assert_eq!(fs::read(&handed).unwrap(), vec![0; 57_000]);
}

// An opener that fails opens nothing: the Toast names its status and
// offers to save the file instead, never that it was opened.
#[test]
fn an_attachment_the_opener_fails_on_offers_to_save_it() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let browser = Browser::exiting(3);
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("PATH", browser.path())
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    let toast = format!("report.pdf: {OPENER} exited with exit status: 3 · s to save");
    let screen = t.snapshot_after(|s| s.contains(&toast)).unwrap();
    assert!(!screen.contains("handed report.pdf"), "{}", screen.text());
    quit(t);
}

// Offline, an attachment cannot come: it says so at once.
#[test]
fn an_attachment_picked_offline_says_so() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    quit(t);

    server.fail(Outage::Offline);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("offline · not downloaded"))
        .unwrap();
    quit(t);
}

// The part asked for by its UID is another Message's once the server
// renumbered the Folder: it must not be saved as this one's.
#[test]
fn an_attachment_of_a_renumbered_folder_is_not_fetched() {
    let newest = message("Ada", "Hello", 19, FakeBody::plain("Hi"));
    let server = FakeImap::start(vec![newest]);
    let theirs = message("Ada", "Contract", 18, contract());
    server.add_folder("Projects", &[], vec![theirs]);
    // The Folder pass walks it alone, so it leaves Projects as it was.
    server.add_folder("[Gmail]/All Mail", &["\\All"], Vec::new());
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Hello")).unwrap();
    show_until(&mut t, "projects", "Projects", "report.pdf");
    // Nor does the index open it again, once it has the body.
    wait_for(|| rows(&home, "NOT bodied") == 0);
    quit(t);

    let stranger = |_| message("Yan", "Stranger", 20, contract());
    server.renumber_folder("Projects", (1..=FIRST_UID).map(stranger).collect());
    server.forget_last_run();
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Hello")).unwrap();
    t.send(Key::Char('/')).unwrap();
    t.send_str("contract").unwrap();
    wait_selected(&mut t, "Contract");
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("the server renumbered its Folder"))
        .unwrap();
    quit(t);
    let part = format!("UID FETCH {FIRST_UID} (UID BODY.PEEK[2])");
    assert!(
        !server.commands().contains(&part),
        "{:#?}",
        server.commands()
    );
}

// An attachment asked for while its Folder is being cached anew is fetched
// once that is done, when its UID names another Message.
#[test]
fn an_attachment_asked_for_during_a_refetch_is_not_another_messages() {
    let newest = message("Ada", "Hello", 19, FakeBody::plain("Hi"));
    let server = FakeImap::start(vec![newest]);
    server.without_gmail();
    let theirs = message("Ada", "Contract", 18, contract());
    server.add_folder("Projects", &[], vec![theirs]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Hello")).unwrap();
    show_until(&mut t, "projects", "Projects", "report.pdf");
    wait_for(|| home.cached_bodies() == 2);
    quit(t);

    let stranger = |_| message("Yan", "Stranger", 20, contract());
    server.renumber_folder("Projects", (1..=FIRST_UID).map(stranger).collect());
    server.forget_last_run();
    server.stall(Stall::Examined);
    let mut t = postal(&home, 120);
    t.wait_until(|s| s.contains("Hello")).unwrap();
    wait_for(|| server.commands().iter().any(|c| c.starts_with("FETCH 2:*")));
    t.send(Key::Char('/')).unwrap();
    t.send_str("contract").unwrap();
    wait_selected(&mut t, "Contract");
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("downloading report.pdf"))
        .unwrap();

    server.release();
    t.wait_until(|s| s.contains("the server renumbered its Folder"))
        .unwrap();
    quit(t);
}

// Mail names the file: one naming a path outside the download directory
// lands inside it all the same.
#[test]
fn a_saved_name_never_leaves_the_download_directory() {
    let body = mixed(vec![
        FakeBody::file("application", "pdf").disposition_param("filename", "../../evil.pdf"),
    ]);
    let server = FakeImap::start(vec![message("Ada", "Evil", 18, body)]);
    let home = Home::for_server(&server);
    let root = tempfile::tempdir().unwrap();
    let downloads = root.path().join("a/b");
    fs::create_dir_all(&downloads).unwrap();
    let mut t = home
        .terminal()
        .size(120, 30)
        .env("XDG_DOWNLOAD_DIR", &downloads)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap();
    t.wait_until(|s| shown(s, "evil.pdf")).unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a ../../evil.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("saved to")).unwrap();
    quit(t);

    let saved: Vec<_> = fs::read_dir(&downloads)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(saved, ["_.._evil.pdf"]);
    assert!(!root.path().join("evil.pdf").exists());
}

// In Reading each unfolded Message lists its files under its header, and
// only the one at the cursor takes labels.
#[test]
fn reading_lists_each_message_s_files_and_labels_the_cursor_s() {
    let server = FakeImap::start(vec![
        message("Ada", "Contract", 17, contract())
            .in_thread(0)
            .unread(),
        message("Bob", "Contract", 18, contract())
            .in_thread(0)
            .unread(),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Enter).unwrap();
    let listed = "report.pdf 56 KB · photo.jpg 6 B";
    let screen = t
        .snapshot_after(|s| s.contains(" 1/2 ") && s.text().matches(listed).count() == 2)
        .unwrap();
    // Right under From and To, with the blank row before the body.
    for sender in ["From    Ada", "From    Bob"] {
        let from = (0..screen.rows())
            .find(|&row| screen.row_text(row).contains(sender))
            .unwrap();
        assert!(screen.row_text(from + 2).contains(listed), "{screen}");
    }

    t.send(Key::Char('s')).unwrap();
    let screen = t
        .snapshot_after(|s| s.contains("a report.pdf 56 KB · s photo.jpg 6 B"))
        .unwrap();
    assert_eq!(screen.text().matches("a report.pdf").count(), 1, "{screen}");
    escape(&mut t, |s| !s.contains("a report.pdf"));
    quit(t);
}

// Attachment labels belong to the Message they were laid out on: once
// Reading leaves it, the keys go back to the list, not to stale labels.
#[test]
fn attachment_hints_end_when_reading_leaves_their_message() {
    let server = FakeImap::start(vec![
        message("Bob", "Lunch", 17, FakeBody::plain("Noon?")),
        message("Ada", "Contract", 18, contract()),
    ]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    let reading = |s: &Screen| !s.contains(" Inbox ") && s.contains("q back");
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| reading(s) && s.contains("report.pdf"))
        .unwrap();
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();

    server.expunge(FIRST_UID + 1);
    t.wait_until(|s| s.contains(" Inbox ") && s.contains("Noon?"))
        .unwrap();
    t.send(Key::Enter).unwrap();
    t.wait_until(|s| reading(s) && s.contains("Noon?")).unwrap();
    quit(t);
}

// An attachment download in flight when the fetch connection drops fails
// cleanly instead of hanging until reconnect.
#[test]
fn an_attachment_in_flight_when_the_connection_drops_reports_it() {
    let server = FakeImap::start(vec![message("Ada", "Contract", 18, contract())]);
    let home = Home::for_server(&server);
    let mut t = postal(&home, 120);
    t.wait_until(|s| shown(s, "report.pdf")).unwrap();

    server.stall(Stall::Part);
    t.send(Key::Char('s')).unwrap();
    t.wait_until(|s| s.contains("a report.pdf")).unwrap();
    t.send(Key::Char('a')).unwrap();
    t.wait_until(|s| s.contains("downloading report.pdf"))
        .unwrap();

    server.fail(Outage::Offline);
    server.release();
    t.wait_until(|s| s.contains("offline · not downloaded"))
        .unwrap();
    quit(t);
}
