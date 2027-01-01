use std::cmp::Ordering;

use serde::{Serialize, Serializer};

/// The Labels of a Gmail Message or Thread, each once, by name without
/// case: decoded for people to read, nested ones in full.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Labels {
    /// One name a line.
    stored: String,
}

impl Labels {
    /// Allocates only to grow the buffer. `name` holds no line break.
    pub fn add(&mut self, name: &str) {
        let mut at = 0;
        for line in self.stored.split_inclusive('\n') {
            match order(line.trim_end_matches('\n'), name) {
                Ordering::Less => at += line.len(),
                Ordering::Equal => return,
                Ordering::Greater => break,
            }
        }

        self.stored.insert(at, '\n');
        self.stored.insert_str(at, name);
    }

    pub fn contains(&self, name: &str) -> bool {
        self.iter().any(|held| held == name)
    }

    pub fn set(&mut self, name: &str, on: bool) {
        if on {
            self.add(name);
        } else {
            let kept = self.stored.split_inclusive('\n');
            self.stored = kept
                .filter(|line| line.trim_end_matches('\n') != name)
                .collect();
        }
    }

    pub fn merge(&mut self, other: &Self) {
        for name in other.iter() {
            self.add(name);
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.stored.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> + Clone {
        self.stored.lines()
    }

    pub fn joined(&self) -> String {
        self.iter().collect::<Vec<_>>().join(", ")
    }

    /// Empties it, its buffer kept.
    pub fn clear(&mut self) {
        self.stored.clear();
    }

    /// Takes the names of `lines`, one each, in place of its own, its buffer
    /// reused.
    pub fn refill(&mut self, lines: &str) {
        self.clear();
        for name in lines.lines() {
            self.add(name);
        }
    }
}

impl Serialize for Labels {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

fn order(a: &str, b: &str) -> Ordering {
    lowercase(a).cmp(lowercase(b)).then_with(|| a.cmp(b))
}

fn lowercase(name: &str) -> impl Iterator<Item = u8> {
    name.bytes().map(|b| b.to_ascii_lowercase())
}
