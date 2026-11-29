//! Changes that must not change the findings' identities, so the ratchet never sees a moved finding as new.

use crate::support::{TempRepo, branching, pierzu, rows, stderr, stdout, unwrapping};
use std::collections::BTreeSet;

const CONFIG: &str = "[metrics.cyclomatic_complexity]\nwarn = 3\n";

const CPP: &str = "int twice(int a) {\n    if (a) { return 1; }\n    if (a > 2) { return 2; }\n    return 0;\n}\n";

fn json(repo: &TempRepo) -> String {
    let output = pierzu(repo, &["check", ".", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    stdout(&output)
}

/// `unit metric fingerprint` of every finding.
fn identities(repo: &TempRepo) -> BTreeSet<String> {
    let report: serde_json::Value = serde_json::from_str(&json(repo)).unwrap();
    rows(&report["findings"], &["unit", "metric", "fingerprint"])
        .into_iter()
        .collect()
}

/// A repository with Rust and C++ findings, and their identities.
fn repo(name: &str) -> (TempRepo, BTreeSet<String>) {
    let repo = TempRepo::new(&format!("stability-{name}"));
    repo.write("pierzu.toml", CONFIG);
    repo.write(
        "src/a.rs",
        format!("{}{}", branching("f", 2), unwrapping("g", 1)),
    );
    repo.write("src/b.cpp", CPP);
    repo.commit("start");
    let before = identities(&repo);
    assert_eq!(before.len(), 3, "{before:?}");
    (repo, before)
}

#[test]
fn blank_lines_and_comments_above_a_unit_change_nothing() {
    let (repo, before) = repo("blank-lines");
    let padded = format!(
        "\n\n// What f does.\n/// Docs.\n\n{}\n\n// g next.\n{}",
        branching("f", 2),
        unwrapping("g", 1)
    );
    repo.write("src/a.rs", padded);
    repo.write("src/b.cpp", format!("// A header comment.\n\n\n{CPP}"));
    assert_eq!(identities(&repo), before);
}

#[test]
fn reordering_functions_changes_nothing() {
    let (repo, before) = repo("reorder");
    repo.write(
        "src/a.rs",
        format!("{}{}", unwrapping("g", 1), branching("f", 2)),
    );
    assert_eq!(identities(&repo), before);
}

#[test]
fn an_unrelated_function_keeps_the_other_findings() {
    let (repo, before) = repo("unrelated");
    repo.write(
        "src/a.rs",
        format!(
            "{}{}{}",
            branching("f", 2),
            unwrapping("added", 1),
            unwrapping("g", 1)
        ),
    );
    let after = identities(&repo);
    assert!(after.is_superset(&before), "{before:?} -> {after:?}");
    assert_eq!(after.len(), before.len() + 1);
}

#[test]
fn a_change_inside_one_function_changes_only_its_findings() {
    let (repo, before) = repo("one-function");
    let busier = "pub fn g(x: Option<u8>) {\n    let y = 1;\n    x.unwrap();\n}\n";
    repo.write("src/a.rs", format!("{}{busier}", branching("f", 2)));
    assert_eq!(
        identities(&repo),
        before,
        "the unwrap in g keeps its identity"
    );
    repo.write("src/a.rs", format!("{}{busier}", branching("f", 3)));
    let after = identities(&repo);
    assert!(
        after.is_superset(&before),
        "a value change keeps the identity: {before:?} -> {after:?}"
    );
}

#[test]
fn running_twice_gives_byte_identical_json() {
    let (repo, _) = repo("twice");
    let first = json(&repo);
    assert_eq!(json(&repo), first);
}
