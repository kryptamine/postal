//! `compose-format = "markdown"` sends a Draft's body twice in a
//! `multipart/alternative`: as written in `text/plain`, and as HTML, its
//! Markdown converted and its signature, Quote and Forward kept as written.
//! An image the body names is a part the HTML shows by its Content-ID.

use crate::support;

use std::fs;

use mail_parser::{MessageParser, PartKind};
use support::{
    editor::{preview_newest, sending},
    fake_imap::{FakeImap, FakeMessage},
    fake_smtp::FakeSmtp,
    home::Home,
};
use tempfile::TempDir;
use termlens::{Key, Screen, Terminal};

/// `$HOME`, with `$EDITOR` copying the Draft as written over the one
/// Postal opens.
struct Desk {
    home: TempDir,
}

impl Desk {
    fn new(draft: &str) -> Self {
        let home = tempfile::tempdir().unwrap();
        fs::write(home.path().join("next.eml"), draft).unwrap();
        fs::write(home.path().join("notes.txt"), "*not* Markdown\n").unwrap();
        Self { home }
    }

    /// Notes the format the editor is told, for the plugin to render it.
    fn editor(&self) -> String {
        let path = self.home.path();
        format!(
            "printenv POSTAL_COMPOSE_FORMAT > '{}'; cp '{}'",
            path.join("format").display(),
            path.join("next.eml").display()
        )
    }

    fn told(&self) -> String {
        fs::read_to_string(self.home.path().join("format")).unwrap()
    }
}

fn listed(screen: &Screen) -> bool {
    screen.contains("Weekly notes")
        && !screen.contains(" Draft ")
        && !screen.contains(" Local Drafts ")
}

/// Postal over `imap` and `smtp`, its editor `editor` at home in `desk`.
fn postal(home: &Home, desk: &Desk, editor: &str) -> Terminal {
    home.terminal()
        .size(100, 30)
        .env("HOME", desk.home.path())
        .env("EDITOR", editor)
        .spawn(env!("CARGO_BIN_EXE_postal"))
        .unwrap()
}

fn image_part(data: &str) -> Option<(String, Vec<u8>)> {
    let parsed = MessageParser::default().parse(data.as_bytes()).unwrap();
    let mut stack = parsed.root_part().children().collect::<Vec<_>>();
    while let Some(part) = stack.pop() {
        if part.is_content_type("image", "png") {
            return Some((
                part.content_id().unwrap().to_owned(),
                part.decoded().into_owned(),
            ));
        }

        stack.extend(part.children());
    }

    None
}

fn inbox() -> FakeImap {
    FakeImap::start(vec![FakeMessage::new(
        "Ada Lovelace",
        "Weekly notes",
        "2024-11-18T09:00:00Z",
    )])
}

/// What the server took once `draft` was composed with `c` and sent from
/// the editor, and the format its editor was told.
fn sent(format: &str, draft: &str) -> (String, String) {
    let (imap, smtp, desk) = (inbox(), FakeSmtp::start(), Desk::new(draft));
    let home = Home::for_servers_with(&imap, &smtp, format);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let received = smtp.received();
    assert_eq!(received.len(), 1);
    (received[0].data.clone(), desk.told())
}

/// The decoded `text/plain` and `text/html` parts of `data`.
fn parts(data: &str) -> (String, String) {
    let parsed = MessageParser::default().parse(data.as_bytes()).unwrap();
    let text = parsed.text_body().next().unwrap();
    assert_eq!(text.content_type().unwrap().subtype(), Some("plain"));
    let html = parsed.html_body().next().unwrap();
    assert!(matches!(html.kind(), PartKind::Html), "{data}");
    let html = html.text().unwrap();

    let text = text.text().unwrap().replace("\r\n", "\n");
    (text, html.replace("\r\n", "\n"))
}

/// A 1×1 PNG, so a decode has real bytes to be equal to.
const CHART: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\rIDATx\x9c\x62\x00\x01\x00\x00\x05\x00\x01\r\n/\xb4\x00\x00\x00\x00IEND\xaeB`\x82";

const MARKDOWN: &str = "compose-format = \"markdown\"\n";

const WRITTEN: &str = "\
Hi Ada,
the plan, line by line:

- a **list** with [a link](https://example.com/plan)
- ~~struck~~ and https://example.com/bare

```
let x = 1;
```

| name | due |
| ---- | --: |
| Ada  | Mon |

<script>alert(1)</script>
";

#[test]
fn markdown_sends_the_body_as_written_beside_its_html() {
    let (data, told) = sent(
        MARKDOWN,
        &format!("To: bob@example.com\nSubject: Plan\n\n{WRITTEN}"),
    );
    assert_eq!(told, "markdown\n");
    assert!(data.contains("multipart/alternative"), "{data}");
    let (text, html) = parts(&data);
    assert_eq!(text, WRITTEN);
    // Raw HTML in the source is text in the HTML, never a tag.
    assert!(!html.contains("<script>"), "{html}");
    insta::assert_snapshot!(html);
}

#[test]
fn a_reply_keeps_its_signature_and_nests_its_quote_as_written() {
    let body = "Sounds good.\n\n-- \nBob\n----\n\nOn 18 Nov 2024, Ada Lovelace wrote:\n\
                > *Shall we?*\n> > Monday\n> back\n";
    let (data, _) = sent(
        MARKDOWN,
        &format!("To: ada@example.com\nSubject: Re: Plan\n\n{body}"),
    );
    let (text, html) = parts(&data);
    assert_eq!(text, body);
    // Under text, a line of dashes would make a setext heading of it.
    assert!(!html.contains("<h2"), "{html}");
    insta::assert_snapshot!(html);
}

#[test]
fn a_forward_converts_only_the_text_written_and_keeps_its_files() {
    let body = "**Read this.**\n\n---------- Forwarded message ---------\nFrom: Ada <ada@example.com>\n\
                Subject: Notes\n\n*as sent*, 1. not a list\n";
    let (data, _) = sent(
        MARKDOWN,
        &format!("To: bob@example.com\nSubject: Fwd: Notes\nAttach: notes.txt\n\n{body}"),
    );
    let parsed = MessageParser::default().parse(data.as_bytes()).unwrap();
    let kind = parsed.content_type().unwrap();
    assert_eq!(kind.subtype(), Some("mixed"), "{data}");
    let attachment = parsed.attachments().next().unwrap();
    assert_eq!(attachment.attachment_name(), Some("notes.txt"));
    assert_eq!(*attachment.decoded(), *b"*not* Markdown\n");
    let (text, html) = parts(&data);
    assert_eq!(text, body);
    assert!(html.contains("<strong>Read this.</strong>"), "{html}");
    assert!(html.contains("*as sent*, 1. not a list"), "{html}");
}

#[test]
fn plain_sends_one_text_part_as_before() {
    let body = "- **not** converted\n";
    let (data, told) = sent(
        "",
        &format!("To: bob@example.com\nSubject: Plain\n\n{body}"),
    );
    assert_eq!(told, "plain\n");
    assert!(!data.contains("multipart"), "{data}");
    assert!(!data.contains("text/html"), "{data}");
    let parsed = MessageParser::default().parse(data.as_bytes()).unwrap();
    assert_eq!(parsed.body_text(0).unwrap().replace("\r\n", "\n"), body);
}

// The preview shows the Draft as it will be read: its HTML laid out, the
// Markdown gone; `v` brings the text that goes beside it back.
#[test]
fn a_markdown_drafts_preview_shows_its_html_and_v_its_text() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Plan\n\n# Plan\n\n- **first**\n- second\n");
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &desk.editor());
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    preview_newest(&mut t);
    // Past the Toast the editor's exit left, which would date the snapshot.
    let rendered = t
        .snapshot_after(|s| s.contains("first") && !s.contains("Saved to Drafts"))
        .unwrap();
    assert!(!rendered.contains("**first**"), "{rendered}");
    insta::assert_snapshot!(rendered);
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| s.contains("- **first**")).unwrap();
    t.send(Key::Char('v')).unwrap();
    t.wait_until(|s| s.contains("first") && !s.contains("**first**"))
        .unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
}

// An image the body names is sent with the Message as a part, and the
// HTML shows it by its Content-ID, so a client lays it out in the text.
#[test]
fn an_image_in_the_body_is_sent_as_a_part_the_html_names() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Chart\n\nChart\n\n![](chart.png)\n");
    fs::write(desk.home.path().join("chart.png"), CHART).unwrap();
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let received = smtp.received();
    assert_eq!(received.len(), 1);
    let data = &received[0].data;
    assert!(data.contains("multipart/related"), "{data}");
    let (text, html) = parts(data);
    assert_eq!(text, "Chart\n\n![](chart.png)\n");
    assert!(html.contains("<img src=\"cid:"), "{html}");
    let (cid, bytes) = image_part(data).unwrap();
    assert!(html.contains(&format!("cid:{cid}\"")), "{html}");
    assert_eq!(bytes, CHART);
    assert!(data.contains("Content-Disposition: inline"), "{data}");
}

// An image the body names that does not open is refused before anything is
// sent, with the Markdown that names it.
#[test]
fn a_missing_image_is_refused_with_its_markdown_named() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Chart\n\n![](gone.png)\n");
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.send(Key::Char('y')).unwrap();
    t.wait_until(|s| s.contains("`![](gone.png)`")).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert!(smtp.received().is_empty());
}

// The limit is the Message's files together: an image and its attachments
// over it are refused, as the attachments alone would be.
#[test]
fn an_image_over_the_limit_with_its_attachments_is_refused() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Heavy\nAttach: big.bin\n\n![](big.png)\n");
    let file = fs::File::create(desk.home.path().join("big.bin")).unwrap();
    file.set_len(10 * 1024 * 1024).unwrap();
    let image = fs::File::create(desk.home.path().join("big.png")).unwrap();
    image.set_len(20 * 1024 * 1024).unwrap();
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.send(Key::Char('y')).unwrap();
    t.wait_until(|s| s.contains("over 25 MB")).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());
    assert!(smtp.received().is_empty());
}

// An attached file wraps the image: `multipart/mixed` over
// `multipart/related` over `multipart/alternative`, the nesting a client
// reads in order.
#[test]
fn an_image_and_its_attachments_go_out_nested() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk =
        Desk::new("To: bob@example.com\nSubject: Chart\nAttach: notes.txt\n\n![](chart.png)\n");
    fs::write(desk.home.path().join("chart.png"), CHART).unwrap();
    fs::write(desk.home.path().join("notes.txt"), "notes\n").unwrap();
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let data = &smtp.received()[0].data;
    let parsed = MessageParser::default().parse(data.as_bytes()).unwrap();
    let root = parsed.root_part();
    assert!(root.is_content_type("multipart", "mixed"), "{data}");
    let children: Vec<_> = root.children().collect();
    assert_eq!(children.len(), 2);
    assert!(children[0].is_content_type("multipart", "related"));
    let related: Vec<_> = children[0].children().collect();
    assert_eq!(related.len(), 2);
    assert!(related[0].is_content_type("multipart", "alternative"));
    let alternative: Vec<_> = related[0].children().collect();
    assert_eq!(alternative.len(), 2);
    assert!(related[1].is_content_type("image", "png"));
    assert!(children[1].is_content_type("text", "plain"));

    let html = alternative
        .into_iter()
        .find(|part| part.is_content_type("text", "html"))
        .unwrap();
    let bytes = html.decoded();
    let html = std::str::from_utf8(&bytes).unwrap();
    let cid = related[1].content_id().unwrap();
    assert!(html.contains(&format!("cid:{cid}\"")), "{html}");
    let names: Vec<String> = parsed
        .attachments()
        .map(|part| part.attachment_name().unwrap().to_owned())
        .collect();
    assert_eq!(names, vec!["chart.png", "notes.txt"]);
}

// An image that points at a URL is shown as written, and no part goes out
// for it.
#[test]
fn a_url_image_stays_as_written_and_no_part_goes_out() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk =
        Desk::new("To: bob@example.com\nSubject: Logo\n\n![](https://example.com/logo.png)\n");
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let data = &smtp.received()[0].data;
    assert!(!data.contains("multipart/related"), "{data}");
    let (_, html) = parts(data);
    assert!(
        html.contains("src=\"https://example.com/logo.png\""),
        "{html}"
    );
    assert!(image_part(data).is_none());
}

// An image path with a space needs Markdown's brackets, and reads the
// file the brackets name.
#[test]
fn an_image_path_with_a_space_reads_the_file_it_names() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Chart\n\n![](<my chart.png>)\n");
    fs::write(desk.home.path().join("my chart.png"), CHART).unwrap();
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let data = &smtp.received()[0].data;
    let (cid, bytes) = image_part(data).unwrap();
    assert_eq!(bytes, CHART);
    let (_, html) = parts(data);
    assert!(html.contains(&format!("cid:{cid}\"")), "{html}");
}

// A space in the path without brackets is not Markdown's image at all, and
// the line stays as written.
#[test]
fn an_image_path_with_a_space_and_no_brackets_stays_as_written() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Chart\n\n![](my chart.png)\n");
    fs::write(desk.home.path().join("my chart.png"), CHART).unwrap();
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let data = &smtp.received()[0].data;
    assert!(!data.contains("multipart/related"), "{data}");
    let (_, html) = parts(data);
    assert!(html.contains("![](my chart.png)"), "{html}");
    assert!(image_part(data).is_none());
}

// An image on the signature line is kept as written and not attached, as
// the signature is not Markdown.
#[test]
fn an_image_on_the_signature_line_is_written_not_attached() {
    let (imap, smtp) = (inbox(), FakeSmtp::start());
    let desk = Desk::new("To: bob@example.com\nSubject: Chart\n\nChart\n\n-- \n![](chart.png)\n");
    fs::write(desk.home.path().join("chart.png"), CHART).unwrap();
    let home = Home::for_servers_with(&imap, &smtp, MARKDOWN);
    let mut t = postal(&home, &desk, &sending(&desk.editor()));
    t.wait_until(listed).unwrap();
    t.send(Key::Char('c')).unwrap();
    t.wait_until(|s| s.contains("Sent") && listed(s)).unwrap();
    t.send(Key::Ctrl('c')).unwrap();
    assert!(t.wait_exit().unwrap().success());

    let data = &smtp.received()[0].data;
    assert!(!data.contains("multipart/related"), "{data}");
    let (_, html) = parts(data);
    assert!(html.contains("![](chart.png)"), "{html}");
    assert!(image_part(data).is_none());
}

// An answer written right under a line it quotes is the user's own, not
// part of the quote, as CommonMark's lazy lines would make it.
#[test]
fn an_answer_under_a_quoted_line_stays_out_of_the_quote() {
    let body = "> Monday?\nYes, Monday.\n";
    let (data, _) = sent(
        MARKDOWN,
        &format!("To: ada@example.com\nSubject: Re: Plan\n\n{body}"),
    );
    let (text, html) = parts(&data);
    assert_eq!(text, body);
    assert!(
        html.contains("</blockquote>\n<p>Yes, Monday.</p>"),
        "{html}"
    );
}
