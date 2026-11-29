//! Metrics are named in plain words everywhere: no code made of two capitals, a hyphen and two digits (or of the
//! prefix of the former built-in findings and capitals) in the repository's files, their paths or what Pierzu prints.

use crate::support::{TempRepo, pierzu, read};
use pierzu_lang::PathPatterns;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// An image: its bytes can look like a code by accident.
const ALLOWED_FILES: &[&str] = &["docs/pierzy_logo.png"];
/// Not part of the repository, and not in `.gitignore`: git's own data and one developer's agent settings.
const FOREIGN: &[&str] = &[".git", ".claude/settings.local.json"];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A code is a whole word, so `SHA-256` and `UTF-16` hold none.
fn is_code_at(bytes: &[u8], at: usize) -> bool {
    let is_word = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_alphanumeric);
    if at > 0 && is_word(bytes.get(at - 1)) {
        return false;
    }
    let numbered = matches!(bytes[at..], [a, b, b'-', c, d, ..]
        if [a, b].iter().all(u8::is_ascii_uppercase) && [c, d].iter().all(u8::is_ascii_digit));
    let built_in =
        matches!(bytes[at..], [b'P', b'Z', b'-', letter, ..] if letter.is_ascii_uppercase());
    (numbered && !is_word(bytes.get(at + 5))) || built_in
}

fn metric_codes(place: &str, bytes: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, line) in bytes.split(|&byte| byte == b'\n').enumerate() {
        for at in 0..line.len() {
            if is_code_at(line, at) {
                let text = String::from_utf8_lossy(line);
                found.push(format!("{place}:{}: {}", index + 1, text.trim()));
            }
        }
    }
    found
}

/// `None` when another program removed the file or folder during the test.
fn unless_gone<T>(result: std::io::Result<T>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => panic!("{error}"),
    }
}

/// The files of the repository that `.gitignore` does not exclude, relative to it with `/`. Links are not followed.
fn repository_files() -> Vec<String> {
    let root = repository();
    let patterns: Vec<String> = std::fs::read_to_string(root.join(".gitignore"))
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    let ignored = PathPatterns::new(&root, &patterns).unwrap();
    let mut folders = vec![String::new()];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        let Some(entries) = unless_gone(std::fs::read_dir(root.join(&folder))) else {
            continue;
        };
        for entry in entries {
            let entry = entry.unwrap();
            let Some(kind) = unless_gone(entry.file_type()) else {
                continue;
            };
            let path = format!("{folder}{}", entry.file_name().to_string_lossy());
            let is_foreign = FOREIGN.contains(&path.as_str());
            if is_foreign || ignored.matches_entry(Path::new(&path), kind.is_dir()) {
                continue;
            }
            if kind.is_dir() {
                folders.push(format!("{path}/"));
            } else if kind.is_file() {
                files.push(path);
            }
        }
    }
    files
}

#[test]
fn the_repository_has_no_metric_codes() {
    let files = repository_files();
    for expected in [
        "README.md",
        "docs/metrics.md",
        ".github/no_findings.py",
        "fixtures/stubs/expected.json",
        "crates/pierzu-cli/tests/repositories/metric_names.rs",
    ] {
        assert!(files.iter().any(|file| file == expected), "{expected}");
    }
    let mut found = Vec::new();
    for file in files {
        found.extend(metric_codes("path", file.as_bytes()));
        if !ALLOWED_FILES.contains(&file.as_str())
            && let Some(contents) = unless_gone(std::fs::read(repository().join(&file)))
        {
            found.extend(metric_codes(&file, &contents));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// What `pierzu <args>` prints in `repo`, without the repository's own path, however it is written.
fn output(repo: &TempRepo, args: &[&str], exit: i32) -> String {
    let output = pierzu(repo, args);
    assert_eq!(output.status.code(), Some(exit), "{args:?}");
    let mut text = String::from_utf8([output.stdout, output.stderr].concat()).unwrap();
    let full = repo.path().canonicalize().unwrap();
    let full = full.to_str().unwrap();
    for form in [
        full,
        full.trim_start_matches(r"\?\"),
        repo.path().to_str().unwrap(),
    ] {
        text = text.replace(form, "");
    }
    text
}

fn copy_fixtures_into(repo: &TempRepo) {
    for file in repository_files() {
        if file.starts_with("fixtures/")
            && let Some(contents) = unless_gone(std::fs::read(repository().join(&file)))
        {
            repo.write(&file, contents);
        }
    }
}

#[test]
fn pierzu_prints_no_metric_codes() {
    let repo = TempRepo::new("metric-names");
    repo.write(
        "a.rs",
        "// pierzu-ignore typo: r\nfn f() {}\n// pierzu-ignore stubs\nfn g() { let = ; }\n",
    );
    copy_fixtures_into(&repo);
    let mut printed = Vec::new();
    let mut run = |args: &[&str], exit: i32, expected: &[&str]| {
        let text = output(&repo, args, exit);
        for part in expected {
            assert!(text.contains(part), "{args:?}: {text}");
        }
        printed.push(text);
    };
    let json = ["check", ".", "--format", "json"];
    run(&["--help"], 0, &["Usage"]);
    run(&["check", "--help"], 0, &["Usage"]);
    run(&["baseline", "--help"], 0, &["Usage"]);
    run(
        &["check", "."],
        0,
        &[
            "Info unreadable_code",
            "Warning suppression_problem",
            "Warning renamed_clones",
        ],
    );
    run(&json, 0, &["\"metric\": \"renamed_clones\""]);
    run(&["baseline", "."], 0, &["entries in"]);
    let baseline = read(&repo, ".pierzu/baseline.json");
    run(&["baseline", ".", "--prune"], 0, &["removed 0 fixed"]);
    run(&json, 0, &["\"passed\": true"]);
    repo.write(".pierzu/baseline.json", "{\"version\": 1}");
    run(&["check", "."], 2, &["version 1 is outdated"]);
    repo.write("pierzu.toml", "[metrics.typo]\n");
    run(&["check", "."], 2, &["unknown metric \"typo\""]);
    printed.push(baseline);
    let found = metric_codes("output", printed.join("\n").as_bytes());
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn finds_codes_only_as_whole_words() {
    let numbered = format!("see {}-{} here", "AB", "12");
    let built_in = format!("a\n{}-{}", "PZ", "WORD");
    assert_eq!(metric_codes("f", numbered.as_bytes()).len(), 1);
    assert_eq!(
        metric_codes("f", built_in.as_bytes()),
        [format!("f:2: {}-{}", "PZ", "WORD")]
    );
    assert_eq!(
        metric_codes(
            "f",
            b"UTF-16, SHA-256, AB-123, sha1, x-01, cyclomatic_complexity"
        ),
        [""; 0]
    );
    let beside = format!("UTF-16 {}-{}_edge", "AB", "12");
    assert_eq!(metric_codes("f", beside.as_bytes()).len(), 1);
}
