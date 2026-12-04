//! Running `pierzu` in temporary repositories.

pub use crate::temp_repo::TempRepo;
use std::process::{Command, Output};

/// Runs `pierzu <args>` with `repo` as the current folder, without the variables that set colour.
pub fn pierzu(repo: &TempRepo, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pierzu"))
        .env_remove("CLICOLOR_FORCE")
        .env_remove("CLICOLOR")
        .env_remove("NO_COLOR")
        .current_dir(repo.path())
        .args(args)
        .output()
        .unwrap()
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// The JSON report of `pierzu check <path>`, which must exit with `0`.
pub fn json_report(repo: &TempRepo, path: &str) -> serde_json::Value {
    let output = pierzu(repo, &["check", path, "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    serde_json::from_str(&stdout(&output)).unwrap()
}

/// `line metric` of each finding of `report`.
pub fn lines_and_metrics(report: &serde_json::Value) -> Vec<String> {
    report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            format!(
                "{} {}",
                finding["line"],
                finding["metric"].as_str().unwrap()
            )
        })
        .collect()
}

/// The export macros found by `pierzu check <path>`, and `line metric` of each finding.
pub fn found_and_findings(repo: &TempRepo, path: &str) -> (Vec<String>, Vec<String>) {
    let report = json_report(repo, path);
    let names = report["summary"]["export_macros"].as_array().unwrap();
    let names = names.iter().map(|name| name.as_str().unwrap().to_owned());
    (names.collect(), lines_and_metrics(&report))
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
