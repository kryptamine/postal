//! The layout process prints a grid, or the final rows made of it, as text
//! when asked, which `scripts/rendered-diff.py` diffs between two builds.

use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn laid_out(html: &str, args: &[&str]) -> Vec<u8> {
    let output = run(html, args);
    assert!(output.status.success());
    output.stdout
}

fn run(html: &str, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_postal"))
        .arg("__lay-out")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(html.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn rows_and_hrefs_print_as_text() {
    let html = r#"<p>Read <a href="https://example.com/notes">the notes</a> 日本</p>"#;
    let text = String::from_utf8(laid_out(html, &["text", "30"])).unwrap();
    assert_eq!(text.lines().next(), Some("fits"));
    assert!(
        text.lines()
            .any(|line| line.trim() == "Read the notes 日本"),
        "{text}"
    );
    assert!(text.ends_with("[1] https://example.com/notes\n"), "{text}");
    assert!(text.lines().all(|line| line == line.trim_end()), "{text}");
}

// A Postal left open while its binary is replaced asks the new one so.
#[test]
fn cols_alone_print_the_encoded_grid() {
    let grid = laid_out("<p>Hello</p>", &["30"]);
    assert_eq!(grid.first_chunk(), Some(&30u32.to_le_bytes()));
}

/// Whether the layout process gave up on `html`, rather than crashed on it.
fn refused(html: &str) -> bool {
    run(html, &["80"]).status.code() == Some(1)
}

// Its five seconds are enough for a small mail to take gigabytes: 600 KB of
// words in litehtml, and in gumbo bold that each paragraph opens again.
#[test]
fn a_layout_past_its_memory_is_given_up() {
    assert!(!refused(&format!("<p>{}", "a ".repeat(30_000))));
    assert!(refused(&format!("<p>{}", "a ".repeat(300_000))));
    let bold: Vec<_> = (0..3_000).map(|i| format!("<p><b class=c{i}>")).collect();
    assert!(refused(&bold.concat()));
}

const CARD: &str =
    include_str!("fixtures/html/the-final-rows-print-as-the-preview-draws-them.html");

fn rows(html: &str, form: &str, cols: &str) -> Vec<String> {
    let text = String::from_utf8(laid_out(html, &[form, cols])).unwrap();
    text.lines().map(|row| row.trim_end().to_owned()).collect()
}

// The grid has a fill where the Preview has a frame, and all the blank rows:
// a diff of grids alone misses whatever is drawn after the layout.
#[test]
fn the_final_rows_print_as_the_preview_draws_them() {
    let edge = "─".repeat(26);
    assert_eq!(
        rows(CARD, "final", "30"),
        [
            "fits",
            &format!(" ┌{edge}┐"),
            " │   Banner                 │",
            &format!(" └{edge}┘"),
            "",
            " Plain bold under red",
            "",
            " Go",
            "",
            " Aside",
        ]
    );
}

// A change of role alone moves no letter, so the plain rows cannot show it.
#[test]
fn the_roles_mark_each_run_of_the_final_rows() {
    let rows = rows(CARD, "roles", "30");
    for run in [
        " Plain [bold|bold ][underline|under] red",
        "[bold fill|Go]",
        " [muted|Aside]",
        " [accent|┌─",
    ] {
        assert!(rows.iter().any(|row| row.contains(run)), "{run}: {rows:#?}");
    }
}

// The Preview shows such a mail in the text View, so it has no final rows.
#[test]
fn a_mail_too_wide_has_no_final_rows() {
    let html = include_str!("fixtures/html/a-mail-too-wide-for-the-pane-falls-back-to-text.html");
    assert_eq!(rows(html, "final", "30"), ["overflows"]);
}
