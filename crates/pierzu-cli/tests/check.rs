// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/cyclomatic_complexity")
}

/// Without the variables that set colour, so the text report is the same for every developer.
fn pierzu(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pierzu"))
        .env_remove("CLICOLOR_FORCE")
        .env_remove("CLICOLOR")
        .env_remove("NO_COLOR")
        .args(args)
        .output()
        .unwrap()
}

fn check(extra: &[&str]) -> Output {
    let path = fixtures();
    let mut args = vec!["check", path.to_str().unwrap()];
    args.extend(extra);
    pierzu(&args)
}

fn stdout(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).unwrap()
}

fn stderr(output: &Output) -> &str {
    std::str::from_utf8(&output.stderr).unwrap()
}

/// `file:line: Severity metric unit: message` on a line for each finding of a check of `path`, from its JSON report.
fn findings(path: &Path) -> String {
    let output = pierzu(&["check", path.to_str().unwrap(), "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let text =
        |finding: &serde_json::Value, field: &str| finding[field].as_str().unwrap().to_owned();
    let lines = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            format!(
                "{}:{}: {} {} {}: {}\n",
                text(finding, "file"),
                finding["line"],
                text(finding, "severity"),
                text(finding, "metric"),
                text(finding, "unit"),
                text(finding, "message"),
            )
        });
    lines.collect()
}

#[test]
fn text_report_lists_the_findings() {
    let output = check(&[]);
    assert_eq!(output.status.code(), Some(0));
    insta::assert_snapshot!(stdout(&output));
}

#[test]
fn colour_is_only_where_it_is_asked_for() {
    const ESCAPE: char = '\x1b';
    assert!(!stdout(&check(&[])).contains(ESCAPE), "not a terminal");
    assert!(stdout(&check(&["--color", "always"])).contains(ESCAPE));
    assert!(!stdout(&check(&["--color", "never"])).contains(ESCAPE));
    let json = check(&["--color", "always", "--format", "json"]);
    assert!(!stdout(&json).contains(ESCAPE));
}

#[test]
fn json_report_is_stable() {
    let output = check(&["--format", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout(&output);
    let version = format!("\"tool_version\": \"{}\"", env!("CARGO_PKG_VERSION"));
    insta::assert_snapshot!(report.replacen(&version, "\"tool_version\": \"<version>\"", 1));
}

#[test]
fn a_missing_path_is_a_tool_error() {
    let output = pierzu(&["check", "does/not/exist"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("pierzu: does/not/exist: "), "{stderr}");
}

#[test]
fn a_path_without_source_files_is_a_tool_error() {
    let readme = fixtures().join("README.md");
    let output = pierzu(&["check", readme.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.contains("no Rust or C++ files to analyze"),
        "{stderr}"
    );
}

#[test]
fn bad_arguments_are_a_tool_error() {
    assert_eq!(check(&["--format", "xml"]).status.code(), Some(2));
    let base = check(&["--base", "main"]);
    assert_eq!(base.status.code(), Some(2));
    assert!(
        stderr(&base).contains("unexpected argument '--base'"),
        "{}",
        stderr(&base)
    );
    assert_eq!(pierzu(&[]).status.code(), Some(2));
}

/// A fresh folder in the system temp dir, outside any repository: its own project root unless it holds `.git`.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("pierzu-cli-{name}-{}", std::process::id()));
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    for (path, content) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    root
}

const COMPLEX: &str = "fn f(a: bool) {\n    if a {}\n    if a {}\n    if a {}\n}\n";

#[test]
fn bad_configuration_is_a_tool_error() {
    for (name, config, error) in [
        ("bad-toml", "ignore = [\n", "pierzu.toml: TOML parse error"),
        (
            "unknown-metric",
            "[metrics.no_such_metric]\nwarn = 1\n",
            "pierzu.toml: unknown metric \"no_such_metric\" in [metrics.no_such_metric]; the metrics you can \
             configure are cognitive_complexity, cyclomatic_complexity, exact_clones, fake_implementations, \
             file_length, function_length, lint_suppressions, nesting_depth, panicking_shortcuts, \
             parameter_count, reimplemented_helpers, renamed_clones, skipped_tests, stubs, swallowed_errors, \
             tests_without_assertions, unsafe_code",
        ),
        (
            "diff-size",
            "[metrics.\"diff_size.lines\"]\nenabled = false\n",
            "pierzu.toml: unknown metric \"diff_size.lines\"",
        ),
    ] {
        let files = [
            ("pierzu.toml", config),
            ("src/a.rs", COMPLEX),
            (".git/HEAD", ""),
        ];
        let root = project(name, &files);
        let output = pierzu(&["check", root.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(2), "{name}");
        assert!(stderr(&output).contains(error), "{}", stderr(&output));
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn configuration_sets_thresholds_and_ignored_paths() {
    let root = project(
        "configured",
        &[
            (
                "pierzu.toml",
                "ignore = [\"gen/\"]\n\n[metrics.cyclomatic_complexity]\nwarn = 4\n",
            ),
            ("src/a.rs", COMPLEX),
            ("gen/b.rs", COMPLEX),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    let report = findings(&root);
    assert!(
        report.contains("src/a.rs:1: Warning cyclomatic_complexity"),
        "{report}"
    );
    assert!(!report.contains("gen/b.rs"), "{report}");
    let gen_only = findings(&root.join("gen"));
    assert!(gen_only.contains("gen/b.rs:1: Warning cyclomatic_complexity"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn allow_in_paths_are_relative_to_the_repository_root_whatever_is_analyzed() {
    let config = "[metrics.cyclomatic_complexity]\nwarn = 4\nallow_in = [\"/src/main.rs\"]\n";
    let root = project(
        "allow-in",
        &[
            ("pierzu.toml", config),
            ("src/main.rs", COMPLEX),
            ("src/lib.rs", COMPLEX),
            ("tools/src/main.rs", COMPLEX),
            (".git/HEAD", ""),
        ],
    );
    for analyzed in [root.clone(), root.join("src"), root.join("tools")] {
        let report = findings(&analyzed);
        assert!(
            !report.lines().any(|line| line.starts_with("src/main.rs:")),
            "{report}"
        );
    }
    let tools = findings(&root.join("tools"));
    assert!(
        tools.contains("tools/src/main.rs:1: Warning cyclomatic_complexity"),
        "{tools}"
    );
    let src = findings(&root.join("src"));
    assert!(
        src.contains("src/lib.rs:1: Warning cyclomatic_complexity"),
        "{src}"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn inline_suppressions_silence_findings_and_are_counted() {
    let source = format!(
        "// pierzu-ignore cyclomatic_complexity: kept simple on purpose\n{COMPLEX}\
         // pierzu-ignore cyclomatic_complexity\nfn g(a: bool) {{\n    if a {{}}\n    if a {{}}\n    if a {{}}\n}}\n"
    );
    let root = project(
        "suppressions",
        &[
            ("pierzu.toml", "[metrics.cyclomatic_complexity]\nwarn = 4\n"),
            ("src/a.rs", source.as_str()),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    let report = findings(&root);
    assert!(!report.contains("cyclomatic_complexity a::f"), "{report}");
    assert!(
        report.contains("src/a.rs:7: Warning suppression_problem a: a suppression needs a reason"),
        "{report}"
    );
    assert!(
        report.contains("src/a.rs:8: Warning cyclomatic_complexity a::g"),
        "{report}"
    );
    let text = stdout(&output);
    assert!(text.contains(", 1 suppressed\n"), "{text}");
    let json = pierzu(&["check", root.to_str().unwrap(), "--format", "json"]);
    let json = stdout(&json);
    assert!(json.contains("\"suppressed\": 1,"), "{json}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn suppressions_naming_unknown_or_disabled_metrics() {
    let source = "// pierzu-ignore cyclomatic-complexity: typo\nfn f() {}\n// pierzu-ignore cognitive_complexity: off\nfn g() {}\n";
    let root = project(
        "suppression-ids",
        &[
            (
                "pierzu.toml",
                "[metrics.cognitive_complexity]\nenabled = false\n",
            ),
            ("src/a.rs", source),
            (".git/HEAD", ""),
        ],
    );
    let report = findings(&root);
    assert!(
        report.contains(
            "src/a.rs:1: Warning suppression_problem a: unknown metric cyclomatic-complexity"
        ),
        "{report}"
    );
    assert!(!report.contains("src/a.rs:3:"), "{report}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn findings_allow_in_hides_are_not_counted_as_suppressed() {
    let source = format!("// pierzu-ignore cyclomatic_complexity: allowed anyway\n{COMPLEX}");
    let root = project(
        "suppressed-allowed",
        &[
            (
                "pierzu.toml",
                "[metrics.cyclomatic_complexity]\nwarn = 4\nallow_in = [\"/src/a.rs\"]\n",
            ),
            ("src/a.rs", source.as_str()),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    let text = stdout(&output);
    assert!(!text.contains("suppressed"), "{text}");
    let report = findings(&root);
    assert!(
        report.contains("src/a.rs:1: Info suppression_problem a: suppresses nothing"),
        "{report}"
    );
    std::fs::remove_dir_all(root).unwrap();
}
