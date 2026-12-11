//! `codesign` as `POSTAL_CODESIGN` runs it: the scripts a test publishes
//! carry no signature, so the fake judges the requirement it is given.

use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

use tempfile::TempDir;

/// The Team ID every Release is signed with.
const TEAM_ID: &str = "98Q4XXFTRN";

pub struct FakeCodesign {
    dir: TempDir,
}

impl FakeCodesign {
    /// Passes a binary checked against Postal's Team ID, as a Release would.
    pub fn signed() -> Self {
        Self::answering(&format!(
            "case \"$*\" in *'certificate leaf[subject.OU] = \"{TEAM_ID}\"'*) exit 0;; esac\n\
             echo 'test-requirement: code failed to satisfy specified code requirement(s)' >&2\nexit 3\n"
        ))
    }

    /// Fails every binary, as one signed by someone else.
    pub fn foreign() -> Self {
        Self::answering(
            "echo 'test-requirement: code failed to satisfy specified code requirement(s)' >&2\nexit 3\n",
        )
    }

    fn answering(body: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("codesign");
        fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Self { dir }
    }

    /// The value of `POSTAL_CODESIGN`.
    pub fn path(&self) -> PathBuf {
        self.dir.path().join("codesign")
    }
}
