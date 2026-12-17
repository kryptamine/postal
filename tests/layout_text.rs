//! The layout process prints a grid as text when asked, which
//! `scripts/rendered-diff.py` diffs between two builds.

use std::{
    io::Write,
    process::{Command, Stdio},
};

fn laid_out(html: &str, args: &[&str]) -> Vec<u8> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_postal"))
        .arg("__lay-out")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(html.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    output.stdout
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
