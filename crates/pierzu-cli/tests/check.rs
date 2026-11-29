// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use std::path::PathBuf;
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/CX-01")
}

fn pierzu(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pierzu"))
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

#[test]
fn text_report_lists_the_findings() {
    let output = check(&[]);
    assert_eq!(output.status.code(), Some(0));
    insta::assert_snapshot!(stdout(&output));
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
            "[metrics.XX-01]\nwarn = 1\n",
            "pierzu.toml: unknown metric \"XX-01\"",
        ),
        (
            "diff-size",
            "[metrics.\"CH-01.lines\"]\nenabled = false\n",
            "pierzu.toml: unknown metric \"CH-01.lines\"",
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
                "ignore = [\"gen/\"]\n\n[metrics.CX-01]\nwarn = 4\n",
            ),
            ("src/a.rs", COMPLEX),
            ("gen/b.rs", COMPLEX),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    let report = stdout(&output);
    assert!(report.contains("src/a.rs:1: Warning CX-01"), "{report}");
    assert!(!report.contains("gen/b.rs"), "{report}");
    let gen_only = pierzu(&["check", root.join("gen").to_str().unwrap()]);
    assert!(stdout(&gen_only).contains("gen/b.rs:1: Warning CX-01"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn allow_in_paths_are_relative_to_the_repository_root_whatever_is_analyzed() {
    let config = "[metrics.CX-01]\nwarn = 4\nallow_in = [\"/src/main.rs\"]\n";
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
        let output = pierzu(&["check", analyzed.to_str().unwrap()]);
        let report = stdout(&output);
        assert!(
            !report.lines().any(|line| line.starts_with("src/main.rs:")),
            "{report}"
        );
    }
    let tools = stdout(&pierzu(&["check", root.join("tools").to_str().unwrap()])).to_owned();
    assert!(
        tools.contains("tools/src/main.rs:1: Warning CX-01"),
        "{tools}"
    );
    let src = stdout(&pierzu(&["check", root.join("src").to_str().unwrap()])).to_owned();
    assert!(src.contains("src/lib.rs:1: Warning CX-01"), "{src}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn inline_suppressions_silence_findings_and_are_counted() {
    let source = format!(
        "// pierzu-ignore CX-01: kept simple on purpose\n{COMPLEX}\
         // pierzu-ignore CX-01\nfn g(a: bool) {{\n    if a {{}}\n    if a {{}}\n    if a {{}}\n}}\n"
    );
    let root = project(
        "suppressions",
        &[
            ("pierzu.toml", "[metrics.CX-01]\nwarn = 4\n"),
            ("src/a.rs", source.as_str()),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    let report = stdout(&output);
    assert!(!report.contains("CX-01 a::f"), "{report}");
    assert!(
        report.contains("src/a.rs:7: Warning PZ-SUPPRESS a: a suppression needs a reason"),
        "{report}"
    );
    assert!(
        report.contains("src/a.rs:8: Warning CX-01 a::g"),
        "{report}"
    );
    assert!(report.contains("\n1 finding suppressed\n"), "{report}");
    let json = pierzu(&["check", root.to_str().unwrap(), "--format", "json"]);
    let json = stdout(&json);
    assert!(json.contains("\"suppressed\": 1,"), "{json}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn suppressions_naming_unknown_or_disabled_metrics() {
    let source = "// pierzu-ignore CX01: typo\nfn f() {}\n// pierzu-ignore CX-02: off\nfn g() {}\n";
    let root = project(
        "suppression-ids",
        &[
            ("pierzu.toml", "[metrics.CX-02]\nenabled = false\n"),
            ("src/a.rs", source),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    let report = stdout(&output);
    assert!(
        report.contains("src/a.rs:1: Warning PZ-SUPPRESS a: unknown metric CX01"),
        "{report}"
    );
    assert!(!report.contains("src/a.rs:3:"), "{report}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn findings_allow_in_hides_are_not_counted_as_suppressed() {
    let source = format!("// pierzu-ignore CX-01: allowed anyway\n{COMPLEX}");
    let root = project(
        "suppressed-allowed",
        &[
            (
                "pierzu.toml",
                "[metrics.CX-01]\nwarn = 4\nallow_in = [\"/src/a.rs\"]\n",
            ),
            ("src/a.rs", source.as_str()),
            (".git/HEAD", ""),
        ],
    );
    let output = pierzu(&["check", root.to_str().unwrap()]);
    let report = stdout(&output);
    assert!(!report.contains("suppressed"), "{report}");
    assert!(
        report.contains("src/a.rs:1: Info PZ-SUPPRESS a: suppresses nothing"),
        "{report}"
    );
    std::fs::remove_dir_all(root).unwrap();
}
