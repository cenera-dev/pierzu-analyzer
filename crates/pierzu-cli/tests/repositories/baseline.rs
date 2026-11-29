//! `pierzu baseline` and `pierzu baseline --prune` on real temporary repositories.

use crate::support::{
    TempRepo, folder_outside_a_repository, pierzu, pierzu_in, read, remove, stderr, stdout,
};

/// Cyclomatic complexity 4: a Warning with `warn = 4`.
fn complex(name: &str) -> String {
    format!("pub fn {name}(a: bool) {{\n    if a {{}}\n    if a {{}}\n    if a {{}}\n}}\n")
}

const CONFIG: &str = "[metrics.cyclomatic_complexity]\nwarn = 4\n";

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

fn advised_folder<'a>(message: &'a str, command: &str) -> &'a str {
    let (_, command) = message
        .split_once(&format!("run `pierzu {command} \""))
        .unwrap();
    command.split_once("\"`").unwrap().0
}

/// What `pierzu baseline` prints when run at the repository root.
fn said(what: &str) -> String {
    format!("{what} in .pierzu/baseline.json\n")
}

fn baseline(repo: &TempRepo) -> serde_json::Value {
    serde_json::from_str(&read(repo, ".pierzu/baseline.json")).unwrap()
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
    let output = pierzu(&repo, &["baseline", "."]);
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
    assert_eq!(baseline["version"], 2);
    assert_eq!(
        baseline["commit"],
        repo.git(&["rev-parse", "HEAD"]).as_str()
    );
    assert_eq!(baseline["metrics"]["cyclomatic_complexity"], 1);
    assert_eq!(baseline["metrics"]["suppression_problem"], 2);
    assert_eq!(baseline["entries"][0]["value"], 4.0);
}

#[test]
fn writes_the_same_bytes_twice() {
    let repo = TempRepo::new("baseline-stable");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("f"));
    repo.commit("start");
    pierzu(&repo, &["baseline", "."]);
    let first = read(&repo, ".pierzu/baseline.json");
    pierzu(&repo, &["baseline", "src"]);
    assert_eq!(read(&repo, ".pierzu/baseline.json"), first);
}

#[test]
fn a_baseline_of_a_folder_keeps_the_entries_of_other_folders() {
    let repo = TempRepo::new("baseline-folder");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("f"));
    repo.write("lib/b.rs", complex("g"));
    repo.commit("start");
    pierzu(&repo, &["baseline", "."]);
    repo.write("src/a.rs", format!("{}{}", complex("f"), complex("h")));
    let output = pierzu(&repo, &["baseline", "src"]);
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
    pierzu(&repo, &["baseline", "."]);
    let commit = baseline(&repo)["commit"].clone();

    repo.write("src/a.rs", "pub fn fixed() {}\n");
    repo.write("src/b.rs", format!("{}{}", complex("kept"), complex("new")));
    repo.write("lib/c.rs", "pub fn outside() {}\n");
    repo.commit("fix one, add one");
    let output = pierzu(&repo, &["baseline", "src", "--prune"]);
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
    let output = pierzu(&repo, &["baseline", ".", "--prune"]);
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
    let output = pierzu(&repo, &["baseline", ".", "--prune"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("baseline format version 7 is not supported"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_baseline_in_the_old_format_stops_every_command_until_it_is_deleted() {
    let repo = TempRepo::new("baseline-old-format");
    repo.write("pierzu.toml", CONFIG);
    let source = format!("// pierzu-ignore typo: reason\n{}", complex("f"));
    repo.write("src/a.rs", &source);
    let old =
        r#"{"version": 1, "tool_version": "0.1.0", "commit": null, "metrics": {}, "entries": []}"#;
    repo.write(".pierzu/baseline.json", old);
    for args in [
        &["check", "."][..],
        &["check", "src"],
        &["check", ".", "--format", "json"],
        &["baseline", "."],
        &["baseline", "src"],
        &["baseline", ".", "--prune"],
    ] {
        let output = pierzu(&repo, args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(stdout(&output), "", "{args:?}");
        let message = stderr(&output);
        assert!(
            message.contains("baseline format version 1 is outdated"),
            "{args:?}: {message}"
        );
        assert!(
            message.contains("; delete this file, run `pierzu check \""),
            "{args:?}: {message}"
        );
        assert_eq!(read(&repo, ".pierzu/baseline.json"), old, "{args:?}");
    }
    let message = stderr(&pierzu(&repo, &["check", "src"]));
    let root = advised_folder(&message, "baseline");
    assert_eq!(advised_folder(&message, "check"), root);
    remove(&repo, ".pierzu/baseline.json");
    let output = pierzu(&repo, &["check", root]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).contains("unknown metric typo; the metric names are "));
    repo.write("src/a.rs", complex("f"));
    let output = pierzu(&repo, &["baseline", root]);
    assert_eq!(stdout(&output), said("wrote 1 entry"));
    let output = pierzu(&repo, &["check", "."]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(stdout(&output).ends_with("ratchet passed\n"));
}

#[test]
fn only_writing_a_baseline_advises_to_delete_one_that_is_newer_or_damaged() {
    let repo = TempRepo::new("baseline-newer-or-damaged");
    repo.write("src/a.rs", complex("f"));
    for contents in ["{\"version\": 3}", "<<<<<<< HEAD"] {
        repo.write(".pierzu/baseline.json", contents);
        for args in [&["check", "."][..], &["baseline", ".", "--prune"]] {
            let output = pierzu(&repo, args);
            assert_eq!(output.status.code(), Some(2), "{args:?}");
            let message = stderr(&output);
            assert!(!message.contains("delete"), "{args:?}: {message}");
        }
        let output = pierzu(&repo, &["baseline", "."]);
        assert_eq!(output.status.code(), Some(2));
        let message = stderr(&output);
        assert!(
            message
                .ends_with("; delete it to write a new baseline from the current findings only\n"),
            "{message}"
        );
        assert_eq!(read(&repo, ".pierzu/baseline.json"), contents);
    }
}

#[test]
fn entries_the_run_could_not_observe_are_kept() {
    let repo = TempRepo::new("baseline-unobserved");
    repo.write("pierzu.toml", CONFIG);
    repo.write("src/a.rs", complex("disabled"));
    repo.write("src/b.rs", complex("allowed"));
    repo.write("src/c.rs", complex("unparsed"));
    repo.commit("start");
    pierzu(&repo, &["baseline", "."]);
    let all = entries(&baseline(&repo));
    assert_eq!(all.len(), 3);

    let unparsed = complex("unparsed").replace("if a {}\n}", "if a {}\n    let = ;\n}");
    assert_ne!(unparsed, complex("unparsed"));
    repo.write("src/c.rs", &unparsed);
    repo.write(
        "pierzu.toml",
        "[metrics.cyclomatic_complexity]\nwarn = 4\nallow_in = [\"/src/b.rs\"]\n",
    );
    let output = pierzu(&repo, &["baseline", ".", "--prune"]);
    assert_eq!(stdout(&output), said("removed 0 fixed entries"));
    repo.write(
        "pierzu.toml",
        "[metrics.cyclomatic_complexity]\nenabled = false\n",
    );
    let output = pierzu(&repo, &["baseline", ".", "--prune"]);
    assert_eq!(stdout(&output), said("removed 0 fixed entries"));
    let output = pierzu(&repo, &["baseline", "."]);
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
    pierzu(&repo, &["baseline", "."]);
    let older = read(&repo, ".pierzu/baseline.json").replace(
        "\"cyclomatic_complexity\": 1",
        "\"cyclomatic_complexity\": 0",
    );
    repo.write(".pierzu/baseline.json", &older);
    let output = pierzu(&repo, &["baseline", "src"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains(
            "metric cyclomatic_complexity changed version; re-baseline at the project root (`pierzu baseline .`)"
        ),
        "{}",
        stderr(&output)
    );
    assert_eq!(read(&repo, ".pierzu/baseline.json"), older);
    assert_eq!(pierzu(&repo, &["baseline", "."]).status.code(), Some(0));
}

#[test]
fn a_repository_without_commits_records_no_commit_and_no_warning() {
    let repo = TempRepo::new("baseline-unborn");
    repo.write("src/a.rs", complex("f"));
    let output = pierzu(&repo, &["baseline", "."]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stderr(&output), "");
    assert!(baseline(&repo)["commit"].is_null());
}

#[test]
fn outside_a_repository_the_commit_is_null() {
    let dir = folder_outside_a_repository("baseline-no-git");
    std::fs::write(dir.join("pierzu.toml"), CONFIG).unwrap();
    std::fs::write(dir.join("src/a.rs"), complex("f")).unwrap();
    let output = pierzu_in(&dir, &["baseline", "."]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let text = std::fs::read_to_string(dir.join(".pierzu/baseline.json")).unwrap();
    let baseline: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(baseline["commit"].is_null());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn outside_a_repository_the_advice_names_the_folder_whose_baseline_is_old() {
    let dir = folder_outside_a_repository("old baseline");
    std::fs::create_dir_all(dir.join("src/.pierzu")).unwrap();
    std::fs::write(dir.join("src/a.rs"), complex("f")).unwrap();
    std::fs::write(dir.join("src/.pierzu/baseline.json"), "{\"version\": 1}").unwrap();
    let message = stderr(&pierzu_in(&dir, &["check", "src"]));
    std::fs::remove_file(dir.join("src/.pierzu/baseline.json")).unwrap();
    let output = pierzu_in(&dir, &["baseline", advised_folder(&message, "baseline")]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = stdout(&pierzu_in(&dir, &["check", "src"]));
    assert!(report.ends_with("ratchet passed\n"), "{report}");
    std::fs::remove_dir_all(&dir).unwrap();
}
