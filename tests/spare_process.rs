//! The layout process kept waiting for the next HTML mail (ADR 0006).

use std::process::Command;

use crate::support;

use support::{
    rendered::{DEFAULT, page, quit, started},
    wait_for,
};
use termlens::{Screen, Terminal};

/// The screen column the right cell starts at, once the table is laid out:
/// it moves with the width, so an old Preview is not taken for a new one.
fn right_cell(screen: &Screen) -> Option<usize> {
    // The list's Snippet has the same words, a space apart.
    (0..screen.rows())
        .map(|row| screen.row_text(row))
        .find(|row| row.contains("Left column  "))?
        .find("Right column")
}

fn children(pid: u32) -> Vec<u32> {
    let output = Command::new("pgrep")
        .args(["-P", &pid.to_string()])
        .output()
        .unwrap();
    let pids = String::from_utf8(output.stdout).unwrap();
    pids.lines()
        .map(|pid| pid.trim().parse().unwrap())
        .collect()
}

fn running(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8(output.stdout).unwrap();
    // An orphan no init reaps, as in a container, stays a zombie.
    !stat.trim().is_empty() && !stat.trim().starts_with('Z')
}

fn kill(pid: u32) {
    let status = Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

/// The one layout process left once the Preview is laid out.
fn spare(t: &Terminal) -> u32 {
    let mut left = Vec::new();
    wait_for(|| {
        left = children(t.pid().unwrap());
        left.len() == 1
    });
    left[0]
}

fn two_columns() -> support::fake_body::FakeBody {
    page("v-switches-between-the-rendered-and-the-text-view")
}

#[test]
fn the_next_layout_takes_the_spare_and_leaves_another() {
    let (mut t, _server) = started(two_columns(), &DEFAULT);
    t.wait_until(|s| right_cell(s).is_some()).unwrap();
    let before = right_cell(&t.screen());
    let first = spare(&t);
    t.resize(112, 40).unwrap();
    wait_for(|| !running(first));
    t.wait_until(|s| right_cell(s).is_some_and(|at| Some(at) != before))
        .unwrap();
    assert_ne!(spare(&t), first);
    quit(t);
}

// A Ctrl-C in `$EDITOR` reaches the whole foreground group, the spare too.
#[test]
fn a_spare_that_died_costs_no_layout() {
    let (mut t, _server) = started(two_columns(), &DEFAULT);
    t.wait_until(|s| right_cell(s).is_some()).unwrap();
    let before = right_cell(&t.screen());
    let dead = spare(&t);
    kill(dead);
    wait_for(|| !running(dead));
    t.resize(112, 40).unwrap();
    wait_for(|| !children(t.pid().unwrap()).contains(&dead));
    assert_ne!(spare(&t), dead);
    t.wait_until(|s| right_cell(s).is_some_and(|at| Some(at) != before))
        .unwrap();
    quit(t);
}

#[test]
fn no_spare_outlives_a_killed_postal() {
    let (mut t, _server) = started(two_columns(), &DEFAULT);
    t.wait_until(|s| right_cell(s).is_some()).unwrap();
    let spare = spare(&t);
    kill(t.pid().unwrap());
    wait_for(|| !running(spare));
}
