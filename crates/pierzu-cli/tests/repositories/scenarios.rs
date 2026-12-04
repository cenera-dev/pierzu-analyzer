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
fn a_health_below_the_minimum_fails_after_the_report() {
    let repo = TempRepo::new("scenario-min-health");
    repo.write("src/a.rs", unwrapping("f", 1));
    let without = pierzu(&repo, &["check", "."]);
    let score: u32 = stdout(&without)
        .lines()
        .find_map(|line| {
            line.strip_prefix("health ")?
                .trim_start()
                .strip_suffix("/100")
        })
        .unwrap()
        .parse()
        .unwrap();
    assert!((2..100).contains(&score), "{score}");
    for format in ["text", "json"] {
        let args = ["check", ".", "--format", format];
        let plain = stdout(&pierzu(&repo, &args));
        for (minimum, exit) in [(1, 0), (score - 1, 0), (score, 0), (score + 1, 1), (100, 1)] {
            let minimum = minimum.to_string();
            let output = pierzu(&repo, &[&args[..], &["--min-health", &minimum]].concat());
            assert_eq!(output.status.code(), Some(exit), "{minimum} {format}");
            assert_eq!(stdout(&output), plain);
            let message = format!("pierzu: health {score}/100 is below the minimum {minimum}\n");
            let expected = if exit == 1 { &*message } else { "" };
            assert_eq!(stderr(&output), expected);
        }
    }
}

#[test]
fn findings_in_test_code_do_not_count_for_the_minimum_health() {
    let repo = TempRepo::new("scenario-min-health-tests");
    repo.write(
        "src/a.rs",
        "pub fn f() {}\n#[cfg(test)]\nmod tests {\n    // #[test]\n    fn t() {}\n}\n",
    );
    let output = pierzu(&repo, &["check", ".", "--min-health", "100"]);
    assert!(
        stdout(&output).contains("skipped_tests"),
        "{}",
        stdout(&output)
    );
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[test]
fn a_closed_error_output_does_not_change_the_exit_code() {
    let repo = TempRepo::new("scenario-closed-stderr");
    repo.write("src/a.rs", unwrapping("f", 1));
    for (args, exit) in [
        (&["check", ".", "--min-health", "100"][..], 1),
        (&["check", "missing"][..], 2),
    ] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let status = std::process::Command::new(env!("CARGO_BIN_EXE_pierzu"))
            .current_dir(repo.path())
            .args(args)
            .stdout(std::process::Stdio::null())
            .stderr(writer)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(exit), "{args:?}");
    }
}

#[test]
fn a_minimum_health_that_is_no_score_is_an_error() {
    let repo = TempRepo::new("scenario-bad-min-health");
    repo.write("src/a.rs", unwrapping("f", 1));
    for minimum in ["0", "101", "-1", "90.5", "high", ""] {
        let output = pierzu(&repo, &["check", ".", "--min-health", minimum]);
        assert_eq!(output.status.code(), Some(2), "{minimum:?}");
        assert!(stdout(&output).is_empty(), "{minimum:?}");
    }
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
