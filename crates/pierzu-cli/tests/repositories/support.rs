//! pierzu-git's temporary repositories, and running `pierzu` in them.

#[path = "../../../pierzu-git/tests/support/temp_repo.rs"]
mod temp_repo;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
pub use temp_repo::TempRepo;

/// Runs `pierzu <args>` with `repo` as the current folder.
pub fn pierzu(repo: &TempRepo, args: &[&str]) -> Output {
    pierzu_in(repo.path(), args)
}

pub fn pierzu_in(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pierzu"))
        .current_dir(folder)
        .args(args)
        .output()
        .unwrap()
}

/// A fresh folder in the system temp folder: Cargo's is inside this repository.
pub fn folder_outside_a_repository(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("pierzu-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("src")).unwrap();
    folder
}

pub fn read(repo: &TempRepo, path: &str) -> String {
    std::fs::read_to_string(repo.path().join(path)).unwrap()
}

pub fn remove(repo: &TempRepo, path: &str) {
    std::fs::remove_file(repo.path().join(path)).unwrap();
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// A Rust function with cyclomatic complexity 1 + `ifs`.
pub fn branching(name: &str, ifs: usize) -> String {
    let body = "    if a {}\n".repeat(ifs);
    format!("pub fn {name}(a: bool) {{\n{body}}}\n")
}

/// A Rust function calling `.unwrap()` `count` times.
pub fn unwrapping(name: &str, count: usize) -> String {
    let body = "    x.unwrap();\n".repeat(count);
    format!("pub fn {name}(x: Option<u8>) {{\n{body}}}\n")
}

/// For each object of the JSON array `array`, its string fields `keys` joined by spaces.
pub fn rows(array: &serde_json::Value, keys: &[&str]) -> Vec<String> {
    array
        .as_array()
        .unwrap()
        .iter()
        .map(|object| {
            let fields: Vec<&str> = keys
                .iter()
                .map(|key| object[*key].as_str().unwrap())
                .collect();
            fields.join(" ")
        })
        .collect()
}
