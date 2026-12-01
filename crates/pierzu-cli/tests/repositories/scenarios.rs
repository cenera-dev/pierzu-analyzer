//! What `pierzu check .` reports in small projects.

use crate::support::{TempRepo, branching, pierzu, rows, stderr, stdout, unwrapping};
use std::path::Path;

struct Outcome {
    exit: Option<i32>,
    /// `file unit metric` of every reported finding.
    reported: Vec<String>,
    suppressed: u64,
}

fn check(name: &str, files: &[(&str, &str)]) -> Outcome {
    let repo = TempRepo::new(&format!("scenario-{name}"));
    repo.write("pierzu.toml", "[metrics.cyclomatic_complexity]\nwarn = 6\n");
    for (path, contents) in files {
        repo.write(path, contents);
    }
    let output = pierzu(&repo, &["check", ".", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|_| panic!("not JSON; stderr: {}", stderr(&output)));
    Outcome {
        exit: output.status.code(),
        reported: rows(&json["findings"], &["file", "unit", "metric"]),
        suppressed: json["summary"]["suppressed"].as_u64().unwrap(),
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_run_remembers_nothing_and_writes_nothing() {
    let repo = TempRepo::new("scenario-no-state");
    repo.write("src/a.rs", unwrapping("f", 1));
    let first = stdout(&pierzu(&repo, &["check", "."]));
    assert!(first.contains("panicking_shortcuts"), "{first}");
    assert_eq!(names_in(repo.path()), [".git", "src"]);
    repo.write(".pierzu/baseline.json", "not even JSON");
    let second = pierzu(&repo, &["check", "."]);
    assert_eq!(second.status.code(), Some(0), "{}", stderr(&second));
    assert_eq!(stdout(&second), first);
    let baseline = repo.path().join(".pierzu/baseline.json");
    assert_eq!(std::fs::read_to_string(baseline).unwrap(), "not even JSON");
    assert_eq!(names_in(repo.path()), [".git", ".pierzu", "src"]);
    assert_eq!(names_in(&repo.path().join(".pierzu")), ["baseline.json"]);
}

#[test]
fn the_baseline_command_is_gone() {
    let repo = TempRepo::new("scenario-no-baseline");
    repo.write("src/a.rs", unwrapping("f", 1));
    let output = pierzu(&repo, &["baseline", "."]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!repo.path().join(".pierzu").exists());
}

#[test]
fn every_finding_is_reported_and_does_not_fail() {
    let outcome = check(
        "every-finding",
        &[
            ("src/a.rs", &branching("f", 11)),
            ("src/b.rs", &unwrapping("g", 2)),
        ],
    );
    assert_eq!(
        outcome.reported,
        [
            "src/a.rs a::f cyclomatic_complexity",
            "src/b.rs b::g panicking_shortcuts",
            "src/b.rs b::g panicking_shortcuts",
        ]
    );
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_suppressed_finding_is_counted() {
    let source = format!(
        "// pierzu-ignore cyclomatic_complexity: a dispatch table\n{}",
        branching("f", 11)
    );
    let outcome = check("suppressed", &[("src/a.rs", &source)]);
    assert!(outcome.reported.is_empty(), "{:?}", outcome.reported);
    assert_eq!(outcome.suppressed, 1);
}

#[test]
fn a_suppression_without_a_reason_warns_and_the_finding_stays() {
    let source = format!(
        "// pierzu-ignore cyclomatic_complexity\n{}",
        branching("f", 11)
    );
    let mut outcome = check("suppression-without-reason", &[("src/a.rs", &source)]);
    outcome.reported.sort();
    assert_eq!(
        outcome.reported,
        [
            "src/a.rs a suppression_problem",
            "src/a.rs a::f cyclomatic_complexity"
        ]
    );
}

#[test]
fn a_generated_file_has_no_findings() {
    let generated = format!("// @generated\n{}", branching("f", 11));
    let outcome = check(
        "generated",
        &[("src/a.rs", &generated), ("src/b.rs", "pub fn g() {}\n")],
    );
    assert!(outcome.reported.is_empty(), "{:?}", outcome.reported);
}
