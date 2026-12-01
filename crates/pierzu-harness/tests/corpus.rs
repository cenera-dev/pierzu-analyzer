// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_harness::corpus::{self, Build, Corpus};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const HARNESS: &str = env!("CARGO_BIN_EXE_pierzu-harness");

struct TempProject(PathBuf);

impl TempProject {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("corpus-{name}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join(".git")).unwrap();
        for (file, text) in files {
            std::fs::write(path.join(file), text).unwrap();
        }
        Self(path)
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Debug, because the tests need no run times.
fn pierzu() -> &'static Path {
    static PIERZU: OnceLock<PathBuf> = OnceLock::new();
    PIERZU.get_or_init(|| corpus::build_pierzu(Build::Debug).unwrap())
}

fn measure(folders: &[&Path]) -> Corpus {
    let folders: Vec<PathBuf> = folders.iter().map(|folder| folder.to_path_buf()).collect();
    corpus::run(pierzu(), &folders)
}

fn exit_code(arguments: &[&Path]) -> Option<i32> {
    let mut harness = Command::new(HARNESS);
    harness.arg("corpus").args(arguments);
    harness.output().unwrap().status.code()
}

fn cells(line: &str) -> Vec<String> {
    line.trim_matches('|')
        .split(" | ")
        .map(|cell| cell.trim().to_owned())
        .collect()
}

/// The rows of the table, each as column name to cell.
fn rows(corpus: &Corpus) -> Vec<BTreeMap<String, String>> {
    let mut lines = corpus.table.lines().filter(|line| line.starts_with('|'));
    let header = cells(lines.next().unwrap());
    lines
        .skip(1)
        .map(|line| header.iter().cloned().zip(cells(line)).collect())
        .collect()
}

#[test]
fn each_project_has_a_row_with_coverage_and_findings() {
    let readable = TempProject::new(
        "readable",
        &[
            ("a.rs", "pub fn a() {\n    todo!()\n}\n"),
            ("corpus-source.txt", "abc1234 | main\n"),
        ],
    );
    let switched_off = TempProject::new(
        "switched-off",
        &[
            ("a.rs", "pub fn a() {\n    todo!()\n}\n"),
            ("pierzu.toml", "[metrics.stubs]\nenabled = false\n"),
        ],
    );
    let unreadable = TempProject::new(
        "unreadable",
        &[(
            "a.rs",
            "fn a() {\n    let x = ;\n}\nfn b() {\n    c();\n}\n",
        )],
    );
    let output = measure(&[&readable.0, &switched_off.0, &unreadable.0]);
    assert_eq!(output.failures, [""; 0]);
    let rows = rows(&output);
    assert_eq!(rows[0]["source"], r"abc1234 \| main");
    assert_eq!(rows[0]["lines measured"], "100.00%");
    assert_eq!(rows[0]["stubs"], "1");
    assert_eq!(rows[0]["unreadable_code"], "0");
    assert_eq!(rows[0]["suppression_problem"], "0");
    assert_eq!(rows[1]["source"], "-");
    assert_eq!(rows[1]["stubs"], "off");
    assert_eq!(rows[2]["lines measured"], "50.00%");
    assert_eq!(rows[2]["functions measured"], "1/2");
    assert_eq!(rows[2]["unreadable_code"], "1");
}

#[test]
fn a_swallowed_preprocessor_line_leaves_its_function_unmeasured() {
    let project = TempProject::new(
        "swallowed",
        &[(
            "a.cpp",
            "void a() {\n#define TEXT R\"(\n)\"\n    b();\n}\nvoid c() {\n    d();\n}\n",
        )],
    );
    let output = measure(&[&project.0]);
    let row = &rows(&output)[0];
    assert_eq!(row["unreadable_code"], "1", "{row:?}");
    assert_eq!(row["functions measured"], "1/2", "{row:?}");
}

#[test]
fn suppressed_and_ignored_code_is_left_out_as_in_check() {
    let project = TempProject::new(
        "suppressed",
        &[
            (
                "a.rs",
                "pub fn a() {\n    // pierzu-ignore stubs: planned\n    todo!()\n}\n",
            ),
            ("generated.rs", "pub fn b() {\n    todo!()\n}\n"),
            ("pierzu.toml", "ignore = [\"generated.rs\"]\n"),
        ],
    );
    let output = measure(&[&project.0]);
    let row = &rows(&output)[0];
    assert_eq!(row["files"], "1");
    assert_eq!(row["stubs"], "0");
}

#[test]
fn a_failed_project_does_not_hide_the_others() {
    let empty = TempProject::new("empty", &[]);
    let good = TempProject::new("good", &[("a.rs", "fn a() {}\n")]);
    let output = measure(&[&empty.0, &good.0]);
    assert_eq!(output.failures.len(), 1);
    assert_eq!(rows(&output).len(), 1);
}

#[test]
fn a_folder_inside_a_project_is_refused() {
    let project = TempProject::new("outer", &[]);
    let inner = project.0.join("inner");
    std::fs::create_dir(&inner).unwrap();
    std::fs::write(inner.join("a.rs"), "fn a() {}\n").unwrap();
    let output = measure(&[&inner]);
    assert!(output.failures[0].contains("not the root of its project"));
}

#[test]
fn missing_folders_and_no_folders_are_usage_errors() {
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corpus-no-such-folder");
    assert_eq!(exit_code(&[&missing]), Some(2));
    assert_eq!(exit_code(&[]), Some(2));
}

#[test]
fn the_findings_are_those_of_check() {
    let project = TempProject::new(
        "same-as-check",
        &[
            ("a.rs", "pub fn a() {\n    todo!()\n}\n"),
            ("allowed.rs", "pub fn b() {\n    todo!()\n}\n"),
            (
                "c.rs",
                "// pierzu-ignore stubs: nothing here\npub fn c(x: Option<u8>) -> u8 {\n    x.unwrap()\n}\n",
            ),
            ("d.rs", "fn d() {\n    let x = ;\n}\n"),
            (
                "pierzu.toml",
                "[metrics.stubs]\nallow_in = [\"allowed.rs\"]\n",
            ),
        ],
    );
    let output = Command::new(pierzu())
        .args(["check", "--format", "json"])
        .arg(&project.0)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let mut expected: BTreeMap<String, usize> = BTreeMap::new();
    for finding in report["findings"].as_array().unwrap() {
        let metric = finding["metric"].as_str().unwrap().to_owned();
        *expected.entry(metric).or_default() += 1;
    }
    let found: BTreeMap<String, usize> = rows(&measure(&[&project.0]))
        .remove(0)
        .into_iter()
        .filter(|(column, _)| !["files", "code lines"].contains(&column.as_str()))
        .filter_map(|(column, cell)| Some((column, cell.parse().ok()?)))
        .filter(|(_, count)| *count > 0)
        .collect();
    assert_eq!(found, expected);
    assert_eq!(found["stubs"], 1);
    assert!(found.len() >= 3, "{found:?}");
}

#[test]
fn the_source_is_read_in_the_encodings_that_powershell_writes() {
    let project = TempProject::new("encodings", &[("a.rs", "fn a() {}\n")]);
    let utf16 = std::iter::once(0xfeff).chain("abc1234\r\n".encode_utf16());
    let utf16: Vec<u8> = utf16.flat_map(u16::to_le_bytes).collect();
    for text in [utf16, b"\xef\xbb\xbfabc1234\r\n".to_vec()] {
        std::fs::write(project.0.join("corpus-source.txt"), text).unwrap();
        assert_eq!(rows(&measure(&[&project.0]))[0]["source"], "abc1234");
    }
}
