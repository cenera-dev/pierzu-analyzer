//! pierzu-git's temporary repositories, and running `pierzu` in them.

#[allow(
    dead_code,
    reason = "shared with pierzu-git's tests; each test file uses part of it"
)]
#[path = "../../../pierzu-git/tests/support/mod.rs"]
mod git;

pub use git::TempRepo;
use std::process::{Command, Output};

pub trait InRepo {
    fn read(&self, path: &str) -> String;
    /// Runs `pierzu <args>` with the repository as the current folder.
    fn pierzu(&self, args: &[&str]) -> Output;
}

impl InRepo for TempRepo {
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.path().join(path)).unwrap()
    }

    fn pierzu(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_pierzu"))
            .current_dir(self.path())
            .args(args)
            .output()
            .unwrap()
    }
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}
