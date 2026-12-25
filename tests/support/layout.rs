//! The layout process of Postal, run by itself on one HTML text.

use std::{
    io::{Read, Write},
    process::{Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};

pub struct LaidOut {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
}

/// Killed after ten seconds: a layout that never ends fails its test.
pub fn run(html: &str, args: &[&str]) -> LaidOut {
    let mut child = Command::new(env!("CARGO_BIN_EXE_postal"))
        .arg("__lay-out")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(html.as_bytes()).unwrap();
    drop(stdin);
    let mut stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).unwrap();
        bytes
    });

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }

        if Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("the layout did not end");
        }

        thread::sleep(Duration::from_millis(5));
    };

    LaidOut {
        status,
        stdout: reader.join().unwrap(),
    }
}

pub fn laid_out(html: &str, args: &[&str]) -> Vec<u8> {
    let output = run(html, args);
    assert!(output.status.success());
    output.stdout
}

pub fn rows(html: &str, form: &str, cols: &str) -> Vec<String> {
    let text = String::from_utf8(laid_out(html, &[form, cols])).unwrap();
    text.lines().map(|row| row.trim_end().to_owned()).collect()
}
