//! `pierzu baseline` and `pierzu baseline --prune` on real temporary repositories.

#![allow(clippy::unwrap_used)]

mod support;

use support::{InRepo, TempRepo, stderr, stdout};

/// Cyclomatic complexity 4: a Warning with `warn = 4`.
fn complex(name: &str) -> String {
    format!("pub fn {name}(a: bool) {{\n    if a {{}}\n    if a {{}}\n    if a {{}}\n}}\n")
}

const CONFIG: &str = "[metrics.CX-01]\nwarn = 4\n";

fn entries(baseline: &serde_json::Value) -> Vec<(String, String)> {
    baseline["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let text = |key: &str| entry[key].as_str().unwrap().to_owned();
            (text("file"), text("unit"))
        })
        .collect()
}

/// What `pierzu baseline` prints when run at the repository root.
fn said(what: &str) -> String {
    format!("{what} in .pierzu/baseline.json\n")
}

fn baseline(repo: &TempRepo) -> serde_json::Value {
    serde_json::from_str(&repo.read(".pierzu/baseline.json")).unwrap()
}

#[test]
fn writes_every_warning_with_the_commit_and_metric_versions() {
    let repo = TempRepo::new("baseline-writes");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("f"));
    repo.write(
        "src/b.rs",
        "pub fn g(x: Option<u8>) -> u8 {\n    x.unwrap()\n}\n",
    );
    repo.commit("start");
    let output = repo.pierzu(&["baseline", "."]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), said("wrote 2 entries"));
    let baseline = baseline(&repo);
    assert_eq!(
        entries(&baseline),
        [
            ("src/a.rs".to_owned(), "a::f".to_owned()),
            ("src/b.rs".to_owned(), "b::g".to_owned())
        ]
    );
    assert_eq!(baseline["version"], 1);
    assert_eq!(
        baseline["commit"],
        repo.git(&["rev-parse", "HEAD"]).as_str()
    );
    assert_eq!(baseline["metrics"]["CX-01"], 1);
    assert_eq!(baseline["metrics"]["PZ-SUPPRESS"], 1);
    assert_eq!(baseline["entries"][0]["value"], 4.0);
}

#[test]
fn writes_the_same_bytes_twice() {
    let repo = TempRepo::new("baseline-stable");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("f"));
    repo.commit("start");
    repo.pierzu(&["baseline", "."]);
    let first = repo.read(".pierzu/baseline.json");
    repo.pierzu(&["baseline", "src"]);
    assert_eq!(repo.read(".pierzu/baseline.json"), first);
}

#[test]
fn a_baseline_of_a_folder_keeps_the_entries_of_other_folders() {
    let repo = TempRepo::new("baseline-folder");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("f"));
    repo.write("lib/b.rs", complex("g"));
    repo.commit("start");
    repo.pierzu(&["baseline", "."]);
    repo.write("src/a.rs", format!("{}{}", complex("f"), complex("h")));
    let output = repo.pierzu(&["baseline", "src"]);
    assert_eq!(stdout(&output), said("wrote 3 entries"));
    assert_eq!(
        entries(&baseline(&repo)),
        [
            ("lib/b.rs".to_owned(), "b::g".to_owned()),
            ("src/a.rs".to_owned(), "a::f".to_owned()),
            ("src/a.rs".to_owned(), "a::h".to_owned())
        ]
    );
}

#[test]
fn prune_removes_fixed_entries_only() {
    let repo = TempRepo::new("baseline-prune");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("fixed"));
    repo.write("src/b.rs", complex("kept"));
    repo.write("lib/c.rs", complex("outside"));
    repo.commit("start");
    repo.pierzu(&["baseline", "."]);
    let commit = baseline(&repo)["commit"].clone();

    repo.write("src/a.rs", "pub fn fixed() {}\n");
    repo.write("src/b.rs", format!("{}{}", complex("kept"), complex("new")));
    repo.write("lib/c.rs", "pub fn outside() {}\n");
    repo.commit("fix one, add one");
    let output = repo.pierzu(&["baseline", "src", "--prune"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stdout(&output), said("removed 1 fixed entry"));
    let pruned = baseline(&repo);
    assert_eq!(
        entries(&pruned),
        [
            ("lib/c.rs".to_owned(), "c::outside".to_owned()),
            ("src/b.rs".to_owned(), "b::kept".to_owned())
        ],
        "only the fixed entry under the analyzed path goes; new findings are not added"
    );
    assert_eq!(pruned["commit"], commit);
}

#[test]
fn prune_without_a_baseline_is_a_tool_error() {
    let repo = TempRepo::new("baseline-prune-missing");
    repo.write("src/a.rs", complex("f"));
    let output = repo.pierzu(&["baseline", ".", "--prune"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("no baseline to prune"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_unreadable_baseline_is_a_tool_error() {
    let repo = TempRepo::new("baseline-corrupt");
    repo.write("src/a.rs", complex("f"));
    repo.write(".pierzu/baseline.json", "{\"version\": 7}");
    let output = repo.pierzu(&["baseline", ".", "--prune"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("baseline format version 7 is not supported"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn entries_the_run_could_not_observe_are_kept() {
    let repo = TempRepo::new("baseline-unobserved");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("disabled"));
    repo.write("src/b.rs", complex("allowed"));
    repo.write("src/c.rs", complex("unparsed"));
    repo.commit("start");
    repo.pierzu(&["baseline", "."]);
    let all = entries(&baseline(&repo));
    assert_eq!(all.len(), 3);

    let unparsed = complex("unparsed").replace("if a {}\n}", "if a {}\n    let = ;\n}");
    assert_ne!(unparsed, complex("unparsed"));
    repo.write("src/c.rs", &unparsed);
    repo.write(
        "pierzu.toml",
        "[metrics.CX-01]\nwarn = 4\nallow_in = [\"/src/b.rs\"]\n",
    );
    let output = repo.pierzu(&["baseline", ".", "--prune"]);
    assert_eq!(stdout(&output), said("removed 0 fixed entries"));
    repo.write("pierzu.toml", "[metrics.CX-01]\nenabled = false\n");
    let output = repo.pierzu(&["baseline", ".", "--prune"]);
    assert_eq!(stdout(&output), said("removed 0 fixed entries"));
    let output = repo.pierzu(&["baseline", "."]);
    assert_eq!(stdout(&output), said("wrote 3 entries"));
    assert_eq!(entries(&baseline(&repo)), all);
}

#[test]
fn a_folder_baseline_is_refused_when_a_kept_metric_changed_version() {
    let repo = TempRepo::new("baseline-version-changed");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("f"));
    repo.write("lib/b.rs", complex("g"));
    repo.commit("start");
    repo.pierzu(&["baseline", "."]);
    let older = repo
        .read(".pierzu/baseline.json")
        .replace("\"CX-01\": 1", "\"CX-01\": 0");
    repo.write(".pierzu/baseline.json", &older);
    let output = repo.pierzu(&["baseline", "src"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "metric CX-01 changed version; re-baseline at the project root (`pierzu baseline .`)"
        ),
        "{}",
        stderr(&output)
    );
    assert_eq!(repo.read(".pierzu/baseline.json"), older);
    assert_eq!(repo.pierzu(&["baseline", "."]).status.code(), Some(0));
}

#[test]
fn a_repository_without_commits_records_no_commit_and_no_warning() {
    let repo = TempRepo::new("baseline-unborn");
    repo.write("src/a.rs", complex("f"));
    let output = repo.pierzu(&["baseline", "."]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert!(baseline(&repo)["commit"].is_null());
}

#[test]
fn outside_a_repository_the_commit_is_null() {
    // The system temp folder: Cargo's is inside this repository.
    let dir =
        std::env::temp_dir().join(format!("pierzu-cli-baseline-no-git-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("pierzu.toml"), CONFIG).unwrap();
    std::fs::write(dir.join("src/a.rs"), complex("f")).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_pierzu"))
        .args(["baseline", dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = std::fs::read_to_string(dir.join(".pierzu/baseline.json")).unwrap();
    let baseline: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(baseline["commit"].is_null());
    std::fs::remove_dir_all(&dir).unwrap();
}
