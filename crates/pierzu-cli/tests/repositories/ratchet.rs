//! `pierzu check` against a committed baseline and against the merge-base (`--base`), with its exit codes.

use crate::support::{TempRepo, pierzu, stderr, stdout};

/// Cyclomatic complexity 1 + `ifs`.
fn function(name: &str, ifs: usize) -> String {
    let body = "    if a {}\n".repeat(ifs);
    format!("pub fn {name}(a: bool) {{\n{body}}}\n")
}

const CONFIG: &str = "[metrics.CX-01]\nwarn = 4\n";

/// `main` with `files` committed, then branch `feature` checked out.
fn repo(name: &str, files: &[(&str, &str)]) -> TempRepo {
    let repo = TempRepo::new(name);
    repo.write("pierzu.toml", CONFIG);
    for (path, contents) in files {
        repo.write(path, contents);
    }
    repo.commit("base");
    repo.git(&["checkout", "--quiet", "-b", "feature"]);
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
    let repo = repo("ratchet-none", &[("src/a.rs", &function("f", 5))]);
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(0));
    assert!(!report.contains("ratchet"), "{report}");
}

#[test]
fn a_new_finding_fails_against_the_committed_baseline() {
    let repo = repo("ratchet-committed-new", &[("src/a.rs", &function("f", 1))]);
    pierzu(&repo, &["baseline", "."]);
    repo.write("src/a.rs", function("f", 5));
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(1), "{report}");
    assert!(
        report.contains("  new: src/a.rs:1 CX-01 a::f: 6\n"),
        "{report}"
    );
    assert!(report.ends_with("ratchet failed\n"), "{report}");
}

#[test]
fn accepted_and_improved_findings_pass() {
    let repo = repo("ratchet-committed-pass", &[("src/a.rs", &function("f", 5))]);
    pierzu(&repo, &["baseline", "."]);
    assert_eq!(check(&repo, &[]).0, Some(0));
    repo.write("src/a.rs", function("f", 4));
    let (code, report) = check(&repo, &[]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        report.contains("  improved: src/a.rs:1 CX-01 a::f: 6 -> 5\n"),
        "{report}"
    );
    assert!(report.ends_with("ratchet passed\n"), "{report}");
}

#[test]
fn on_the_fly_compares_with_the_merge_base_and_reports_changed_files_only() {
    let repo = repo(
        "ratchet-on-the-fly",
        &[
            ("src/a.rs", &function("f", 4)),
            ("src/old.rs", &function("g", 4)),
        ],
    );
    repo.write("src/a.rs", function("f", 6));
    repo.commit("worse");
    let (code, report) = check(&repo, &["--base", "main"]);
    assert_eq!(code, Some(1), "{report}");
    assert!(
        report.contains("  worse: src/a.rs:1 CX-01 a::f: 5 -> 7\n"),
        "{report}"
    );
    assert!(
        !report.contains("old.rs"),
        "an untouched file is not reported: {report}"
    );
    assert!(
        !repo.path().join(".pierzu").exists(),
        "on the fly, nothing is written"
    );
}

#[test]
fn deleting_a_file_fixes_its_findings() {
    let repo = repo(
        "ratchet-deleted",
        &[
            ("src/a.rs", &function("f", 5)),
            ("src/b.rs", &function("g", 1)),
        ],
    );
    repo.remove("src/a.rs");
    repo.commit("delete a");
    let (code, report) = check(&repo, &["--base", "main"]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        report.contains("  fixed: src/a.rs CX-01 a::f: 6\n"),
        "{report}"
    );
}

#[test]
fn a_shallow_clone_without_the_merge_base_is_a_tool_error() {
    let origin = repo("ratchet-shallow-origin", &[("src/a.rs", &function("f", 1))]);
    origin.write("src/a.rs", function("f", 2));
    origin.commit("one");
    origin.write("src/a.rs", function("f", 3));
    origin.commit("two");
    let clone = TempRepo::clone_from(
        &origin,
        "ratchet-shallow",
        &["--depth=1", "--branch=feature"],
    );
    clone.git(&["fetch", "--quiet", "--depth=1", "origin", "main:main"]);
    let output = pierzu(&clone, &["check", ".", "--base", "main"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("fetch-depth: 0"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn json_carries_the_ratchet() {
    let repo = repo("ratchet-json", &[("src/a.rs", &function("f", 1))]);
    repo.write("src/a.rs", function("f", 5));
    repo.commit("new finding");
    let (code, report) = check(&repo, &["--base", "main", "--format", "json"]);
    assert_eq!(code, Some(1));
    let json: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(json["ratchet"]["passed"], false);
    assert_eq!(json["ratchet"]["new"][0]["unit"], "a::f");
    let (_, without) = check(&repo, &["--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&without).unwrap();
    assert!(json["ratchet"].is_null());
}

#[test]
fn findings_the_merge_base_could_not_measure_never_fail() {
    let broken = function("f", 5).replace("if a {}\n}", "if a {}\n    let = ;\n}");
    let repo = repo("ratchet-unmeasured-base", &[("src/a.rs", &broken)]);
    repo.write("src/a.rs", function("f", 5));
    repo.commit("fix the syntax error");
    let (code, report) = check(&repo, &["--base", "main"]);
    assert_eq!(code, Some(0), "{report}");
    assert!(
        report.contains("  new: src/a.rs:1 CX-01 a::f: 6 (does not fail: "),
        "{report}"
    );
    assert!(
        report.contains(
            "  notice: src/a.rs could not be fully analyzed at the base: its new and worse findings never fail\n"
        ),
        "{report}"
    );
    assert!(report.contains("\nproject health "), "{report}");
}

#[test]
fn uncommitted_changes_are_out_of_scope_with_a_warning() {
    let repo = repo("ratchet-uncommitted", &[("src/a.rs", &function("f", 1))]);
    repo.write("src/a.rs", function("f", 5));
    let output = pierzu(&repo, &["check", ".", "--base", "main"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        stderr(&output)
            .contains("uncommitted changes are analyzed, but only files changed in commits"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn git_and_baseline_problems_are_tool_errors() {
    let repo = repo("ratchet-errors", &[("src/a.rs", &function("f", 1))]);
    let output = pierzu(&repo, &["check", ".", "--base", "no-such-branch"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("base ref `no-such-branch` does not exist"));
    repo.write(".pierzu/baseline.json", "not json");
    let output = pierzu(&repo, &["check", "."]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("not a baseline file"),
        "{}",
        stderr(&output)
    );
}
