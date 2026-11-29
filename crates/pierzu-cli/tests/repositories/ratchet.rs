//! `pierzu check` against a committed baseline, with its exit codes.

use crate::support::{TempRepo, branching, pierzu, remove, rows, stderr, stdout, unwrapping};

const CONFIG: &str = "[metrics.cyclomatic_complexity]\nwarn = 4\n";

fn repo(name: &str, files: &[(&str, &str)]) -> TempRepo {
    let repo = TempRepo::new(name);
    repo.write("pierzu.toml", CONFIG);
    for (path, contents) in files {
        repo.write(path, contents);
    }
    repo
}

fn check(repo: &TempRepo, extra: &[&str]) -> (Option<i32>, String) {
    let mut args = vec!["check", "."];
    args.extend(extra);
    let output = pierzu(repo, &args);
    assert!(
        output.status.code() == Some(2) || stderr(&output).is_empty(),
        "{}",
        stderr(&output)
    );
    (output.status.code(), stdout(&output))
}

#[test]
fn without_a_baseline_findings_do_not_fail() {
    let repo = repo("ratchet-none", &[("src/a.rs", &branching("f", 5))]);
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(0));
    assert!(!report.contains("ratchet"), "{report}");
}

#[test]
fn a_new_finding_fails_against_the_committed_baseline() {
    let repo = repo("ratchet-committed-new", &[("src/a.rs", &branching("f", 1))]);
    pierzu(&repo, &["baseline", "."]);
    repo.write("src/a.rs", branching("f", 5));
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(1), "{report}");
    assert!(
        report.contains("  new: src/a.rs:1 cyclomatic_complexity a::f: 6\n"),
        "{report}"
    );
    assert!(report.ends_with("ratchet failed\n"), "{report}");
}

#[test]
fn accepted_and_improved_findings_pass() {
    let repo = repo(
        "ratchet-committed-pass",
        &[("src/a.rs", &branching("f", 5))],
    );
    pierzu(&repo, &["baseline", "."]);
    assert_eq!(check(&repo, &[]).0, Some(0));
    repo.write("src/a.rs", branching("f", 4));
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        report.contains("  improved: src/a.rs:1 cyclomatic_complexity a::f: 6 -> 5\n"),
        "{report}"
    );
    assert!(report.ends_with("ratchet passed\n"), "{report}");
}

#[test]
fn deleting_a_file_fixes_its_findings() {
    let repo = repo(
        "ratchet-deleted",
        &[
            ("src/a.rs", &branching("f", 5)),
            ("src/b.rs", &branching("g", 1)),
        ],
    );
    pierzu(&repo, &["baseline", "."]);
    remove(&repo, "src/a.rs");
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        report.contains("  fixed: src/a.rs cyclomatic_complexity a::f: 6\n"),
        "{report}"
    );
}

#[test]
fn json_carries_the_ratchet() {
    let repo = repo("ratchet-json", &[("src/a.rs", &branching("f", 1))]);
    let (_, without) = check(&repo, &["--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&without).unwrap();
    assert!(json["ratchet"].is_null());
    pierzu(&repo, &["baseline", "."]);
    repo.write("src/a.rs", branching("f", 5));
    let (code, report) = check(&repo, &["--format", "json"]);
    assert_eq!(code, Some(1));
    let json: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(json["version"], 7);
    assert_eq!(json["ratchet"]["passed"], false);
    assert_eq!(json["ratchet"]["new"][0]["unit"], "a::f");
}

#[test]
fn a_corrupt_baseline_is_a_tool_error() {
    let repo = repo("ratchet-errors", &[("src/a.rs", &branching("f", 1))]);
    repo.write(".pierzu/baseline.json", "not json");
    let output = pierzu(&repo, &["check", "."]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("not a baseline file"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn suppressing_one_of_two_accepted_matches_does_not_renumber_the_other() {
    let source = unwrapping("f", 2);
    let suppressed_first = source.replacen(
        "    x.unwrap();\n",
        "    // pierzu-ignore panicking_shortcuts: checked above\n    x.unwrap();\n",
        1,
    );
    let repo = repo("ratchet-numbered", &[("src/a.rs", source.as_str())]);
    let fingerprints = |report: &str| {
        let json: serde_json::Value = serde_json::from_str(report).unwrap();
        rows(&json["findings"], &["fingerprint"])
    };
    let before = fingerprints(&check(&repo, &["--format", "json"]).1);
    pierzu(&repo, &["baseline", "."]);
    repo.write("src/a.rs", suppressed_first);
    let (code, report) = check(&repo, &["--format", "json"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(fingerprints(&report), [before[1].as_str()]);
}
