//! The size of a pull request (`check --base`): changed lines and files, without the excluded files.

use crate::support::{TempRepo, pierzu, stderr, stdout};

fn lines(count: usize) -> String {
    (0..count).map(|line| format!("// line {line}\n")).collect()
}

/// `main` with a small `src/lib.rs`, then branch `feature` checked out.
fn repo(name: &str) -> TempRepo {
    let repo = TempRepo::new(name);
    repo.write("src/lib.rs", "pub fn f() {}\n");
    repo.commit("base");
    repo.git(&["checkout", "--quiet", "-b", "feature"]);
    repo
}

fn check(repo: &TempRepo) -> String {
    let output = pierzu(repo, &["check", ".", "--base", "main"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    stdout(&output)
}

#[test]
fn a_large_change_is_reported_but_never_fails() {
    let repo = repo("diff-size-large");
    repo.write("src/big.rs", lines(250));
    repo.write("src/other.rs", lines(150));
    repo.commit("big change");
    let report = check(&repo);
    assert!(
        report
            .contains("<diff>:1: Warning CH-01.lines <diff>: lines changed 400 (threshold 400)\n"),
        "{report}"
    );
    assert!(!report.contains("CH-01.files"), "{report}");
    assert!(report.ends_with("ratchet passed\n"), "{report}");
}

#[test]
fn many_files_are_reported() {
    let repo = repo("diff-size-files");
    for index in 0..15 {
        repo.write(&format!("src/f{index}.rs"), "pub fn g() {}\n");
    }
    repo.commit("many files");
    let report = check(&repo);
    assert!(
        report.contains("<diff>:1: Warning CH-01.files <diff>: files changed 15 (threshold 15)\n"),
        "{report}"
    );
}

#[test]
fn excluded_files_do_not_count() {
    let repo = repo("diff-size-excluded");
    repo.write("pierzu.toml", "ignore = [\"vendor/\"]\n");
    repo.write("Cargo.lock", lines(500));
    repo.write("fixtures/CX-01/a.rs", lines(500));
    repo.write("src/generated.rs", format!("// @generated\n{}", lines(500)));
    repo.write("vendor/lib.rs", lines(500));
    repo.write("docs/guide.md", lines(10));
    repo.commit("lock file, fixtures, generated and vendored code");
    let report = check(&repo);
    assert!(!report.contains("CH-01"), "{report}");
}

#[test]
fn for_a_moved_file_the_new_path_decides() {
    let repo = repo("diff-size-moved");
    let config = "ignore = [\"vendor/\"]\n\n[metrics.\"CH-01.lines\"]\nwarn = 1\n";
    repo.write("pierzu.toml", config);
    repo.write("vendor/big.rs", lines(500));
    repo.write("src/out.rs", lines(500));
    repo.commit("vendored");
    repo.git(&["branch", "--quiet", "--force", "main"]);
    repo.git(&["mv", "vendor/big.rs", "src/big.rs"]);
    repo.write("src/big.rs", format!("{}// one more\n", lines(500)));
    repo.commit("move out of vendor/");
    assert!(check(&repo).contains("lines changed 1 "));
    repo.git(&["branch", "--quiet", "--force", "main"]);
    repo.git(&["mv", "src/out.rs", "vendor/out.rs"]);
    repo.write("vendor/out.rs", format!("{}// one more\n", lines(500)));
    repo.commit("move into vendor/");
    assert!(!check(&repo).contains("CH-01"));
}

#[test]
fn only_files_under_the_analyzed_folder_count() {
    let repo = repo("diff-size-folder");
    repo.write("other/big.rs", lines(500));
    repo.commit("elsewhere");
    let output = pierzu(&repo, &["check", "src", "--base", "main"]);
    assert!(!stdout(&output).contains("CH-01"), "{}", stdout(&output));
}

#[test]
fn allow_in_is_refused_for_diff_metrics() {
    let repo = repo("diff-size-allow-in");
    repo.write(
        "pierzu.toml",
        "[metrics.\"CH-01.lines\"]\nallow_in = [\"src/\"]\n",
    );
    let output = pierzu(&repo, &["check", "."]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("CH-01.lines measures a change, not files: remove `allow_in`"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn without_a_base_there_is_no_diff_size() {
    let repo = repo("diff-size-no-base");
    repo.write("src/big.rs", lines(500));
    repo.commit("big change");
    let output = pierzu(&repo, &["check", "."]);
    assert!(!stdout(&output).contains("CH-01"), "{}", stdout(&output));
}
