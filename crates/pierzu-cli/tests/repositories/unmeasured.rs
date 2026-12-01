//! Code Pierzu could not measure never counts as fixed.

use crate::support::{TempRepo, branching, pierzu, read, stderr, stdout};

/// `src/a.rs` and `src/b.rs`, each with one accepted finding.
fn repo_with_a_baseline(name: &str) -> TempRepo {
    let repo = TempRepo::new(&format!("unmeasured-{name}"));
    repo.write("pierzu.toml", "[metrics.cyclomatic_complexity]\nwarn = 4\n");
    repo.write("src/a.rs", branching("f", 5));
    repo.write("src/b.rs", branching("g", 5));
    let output = pierzu(&repo, &["baseline", "."]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    repo
}

#[test]
fn a_function_taken_by_a_preprocessor_line_does_not_look_fixed() {
    let repo = TempRepo::new("unmeasured-swallowed");
    repo.write("src/a.cpp", "#define E\nvoid f() { abort(); }\n");
    pierzu(&repo, &["baseline", "."]);
    let accepted = read(&repo, ".pierzu/baseline.json");
    assert!(accepted.contains("panicking_shortcuts"), "{accepted}");
    repo.write("src/a.cpp", "#define E \nvoid f() { abort(); }\n");
    let check = stdout(&pierzu(&repo, &["check", "."]));
    assert!(check.contains("0 improved, 0 fixed\n"), "{check}");
    pierzu(&repo, &["baseline", ".", "--prune"]);
    assert_eq!(read(&repo, ".pierzu/baseline.json"), accepted);
}

#[test]
fn suppressing_the_parse_error_does_not_make_the_findings_look_fixed() {
    let repo = repo_with_a_baseline("suppressed-parse-error");
    let accepted = read(&repo, ".pierzu/baseline.json");
    let broken = branching("f", 5).replace(
        "if a {}\n}",
        "if a {}\n    // pierzu-ignore unreadable_code: wip\n    let = ;\n}",
    );
    assert!(broken.contains("pierzu-ignore"));
    repo.write("src/a.rs", broken);
    let check = stdout(&pierzu(&repo, &["check", "."]));
    assert!(check.contains("1 finding suppressed"), "{check}");
    assert!(check.contains("0 improved, 0 fixed\n"), "{check}");
    pierzu(&repo, &["baseline", ".", "--prune"]);
    assert_eq!(read(&repo, ".pierzu/baseline.json"), accepted);
}
