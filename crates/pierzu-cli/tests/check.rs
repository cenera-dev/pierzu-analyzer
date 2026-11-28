#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/CX-01")
}

fn pierzu(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pierzu"))
        .args(args)
        .output()
        .unwrap()
}

fn check(extra: &[&str]) -> Output {
    let path = fixtures();
    let mut args = vec!["check", path.to_str().unwrap()];
    args.extend(extra);
    pierzu(&args)
}

fn stdout(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).unwrap()
}

#[test]
fn text_report_lists_the_findings() {
    let output = check(&[]);
    assert_eq!(output.status.code(), Some(0));
    insta::assert_snapshot!(stdout(&output));
}

#[test]
fn json_report_is_stable() {
    let output = check(&["--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout(&output);
    let version = format!("\"tool_version\": \"{}\"", env!("CARGO_PKG_VERSION"));
    insta::assert_snapshot!(report.replacen(&version, "\"tool_version\": \"<version>\"", 1));
}

#[test]
fn a_missing_path_is_a_tool_error() {
    let output = pierzu(&["check", "does/not/exist"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("pierzu: does/not/exist: "), "{stderr}");
}

#[test]
fn a_path_without_source_files_is_a_tool_error() {
    let readme = fixtures().join("README.md");
    let output = pierzu(&["check", readme.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("no Rust or C++ files to analyze"),
        "{stderr}"
    );
}

#[test]
fn bad_arguments_are_a_tool_error() {
    assert_eq!(check(&["--format", "xml"]).status.code(), Some(2));
    assert_eq!(pierzu(&[]).status.code(), Some(2));
}
