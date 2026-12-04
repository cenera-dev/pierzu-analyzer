//! `pierzu check --changed-since` on real repositories, outside the folder of this one.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_git::TemporaryFolder;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Runs in a folder without the variables of a hook, which point Git at the repository of the developer.
fn command(program: &str, folder: &Path) -> Command {
    let mut command = Command::new(program);
    for (variable, _) in std::env::vars_os() {
        if variable.to_string_lossy().starts_with("GIT_") {
            command.env_remove(variable);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("LC_ALL", "C")
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .current_dir(folder);
    command
}

fn git_in(folder: &Path, args: &[&str]) -> String {
    let output = command("git", folder)
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Without the variables that set colour, so the text report is the same for every developer.
fn pierzu_in(folder: &Path, args: &[&str]) -> Output {
    let program = env!("CARGO_BIN_EXE_pierzu");
    command(program, folder)
        .env_remove("CLICOLOR_FORCE")
        .env_remove("CLICOLOR")
        .env_remove("NO_COLOR")
        .args(args)
        .output()
        .unwrap()
}

struct Sandbox {
    folder: TemporaryFolder,
}

impl Sandbox {
    fn empty() -> Self {
        let folder = TemporaryFolder::new().unwrap();
        let sandbox = Self { folder };
        sandbox.git(&["init", "--quiet", "--initial-branch=main"]);
        for (key, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.com"),
            ("core.autocrlf", "false"),
            ("commit.gpgsign", "false"),
            // A commit can start Git's background maintenance, which writes into .git while a test compares it.
            ("maintenance.auto", "false"),
            ("gc.auto", "0"),
        ] {
            sandbox.git(&["config", key, value]);
        }
        sandbox
    }

    fn new(files: &[(&str, &str)]) -> Self {
        let sandbox = Self::empty();
        for (path, text) in files {
            sandbox.write(path, text);
        }
        sandbox.commit();
        sandbox
    }

    fn path(&self) -> &Path {
        self.folder.path()
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn remove(&self, path: &str) {
        std::fs::remove_file(self.path().join(path)).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        git_in(self.path(), args)
    }

    fn commit(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", "change"]);
    }

    fn check(&self, args: &[&str]) -> Output {
        let arguments = [&["check", "."], args].concat();
        pierzu_in(self.path(), &arguments)
    }

    /// The rows of the report of `--changed-since main`, and the exit code.
    fn changed(&self) -> (i32, Vec<String>) {
        results(&self.check(&["--changed-since", "main"]))
    }
}

/// `file:line rule change` for each row of the report: `a.rs:3 cyclomatic_complexity was 11`, or
/// `a.rs:- review configuration` for a change that a person has to look at.
fn results(output: &Output) -> (i32, Vec<String>) {
    let text = stdout(output);
    let mut file = "";
    let mut places = Vec::new();
    for line in text.lines().take_while(|line| !line.starts_with("---")) {
        if !line.starts_with(' ') {
            file = line.split("  ").next().unwrap();
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let is_row = words.len() >= 3
            && ["error", "warning", "info", "review"].contains(&words[1])
            && (words[0] == "-" || words[0].parse::<usize>().is_ok());
        if !is_row {
            continue;
        }
        let what = match words[1] {
            "review" => format!("review {}", words[2]),
            _ => {
                let change = line.rsplit_once(" (").unwrap().1.trim_end_matches(')');
                format!("{} {change}", words[2])
            }
        };
        places.push(format!("{file}:{} {what}", words[0]));
    }
    (output.status.code().unwrap(), places)
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[track_caller]
fn assert_error(output: &Output, words: &str) {
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(stderr(output).contains(words), "{output:?}");
    assert!(output.stdout.is_empty(), "{output:?}");
}

/// Its cyclomatic complexity is `branches` + 1.
fn function(name: &str, branches: usize) -> String {
    let lines = (0..branches).map(|n| format!("    if a > {n} {{ go{n}(); }}\n"));
    format!("fn {name}(a: u8) {{\n{}}}\n", lines.collect::<String>())
}

const COMPLEX: usize = 10;

#[track_caller]
fn assert_unchanged(
    before: &BTreeMap<PathBuf, Vec<u8>>,
    after: &BTreeMap<PathBuf, Vec<u8>>,
    context: &str,
) {
    let changed: Vec<&PathBuf> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .collect();
    assert!(changed.is_empty(), "{context}: changed {changed:?}");
}

fn contents(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    found
}

#[test]
fn new_and_worse_findings_fail() {
    let sandbox = Sandbox::new(&[("a.rs", &function("f", COMPLEX))]);
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.write("a.rs", &function("f", COMPLEX + 2));
    let worse = "a.rs:1 cyclomatic_complexity was 11".to_owned();
    assert_eq!(sandbox.changed(), (1, vec![worse]));
    sandbox.write("a.rs", &function("f", COMPLEX - 1));
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.write("b.rs", &function("g", COMPLEX));
    let new = ["cyclomatic_complexity", "reimplemented_helpers"]
        .map(|metric| format!("b.rs:1 {metric} new"));
    assert_eq!(sandbox.changed(), (1, new.to_vec()));
}

#[test]
fn the_report_says_what_it_was_and_with_what_it_is_compared() {
    let sandbox = Sandbox::new(&[("a.rs", &function("f", COMPLEX))]);
    let base = sandbox.git(&["rev-parse", "HEAD"]);
    sandbox.write("a.rs", &function("f", COMPLEX + 2));
    sandbox.write("b.rs", "fn g(x: Option<u8>) { x.expect(\"it\"); }\n");
    let output = sandbox.check(&["--changed-since", "main"]);
    let expected = format!(
        "a.rs\n  \
         1  warning  cyclomatic_complexity  a::f (was 11)\n     \
         cyclomatic complexity 13 (threshold 10)\n     \
         hint: Move a group of branches into its own function, or replace a long if/else chain with a table or a match.\n\n\
         b.rs\n  \
         1  info     panicking_shortcuts    b::g (new)\n     \
         `.expect(..)` panics on `None` / `Err`\n     \
         hint: Return the error or handle it. Do not stop the program.\n\n\
         {}\n\
         compared with  main ({})\n\
         new or worse   1 finding\n\
         information    1 finding\n\
         measured       100% of the code lines\n",
        "-".repeat(40),
        &base[..10]
    );
    assert_eq!(stdout(&output), expected);
    assert!(output.stderr.is_empty());
}

#[test]
fn only_information_does_not_fail() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write("a.rs", "fn f(x: Option<u8>) { x.expect(\"it\"); }\n");
    let new = "a.rs:1 panicking_shortcuts new".to_owned();
    assert_eq!(sandbox.changed(), (0, vec![new]));
}

#[test]
fn staged_unstaged_untracked_and_committed_work_is_the_change() {
    let worse = || vec!["a.rs:1 cyclomatic_complexity new".to_owned()];
    let sandbox = Sandbox::new(&[("a.rs", "fn f(a: u8) {}\n")]);
    sandbox.write("a.rs", &function("f", COMPLEX));
    assert_eq!(sandbox.changed(), (1, worse()), "unstaged");
    sandbox.git(&["add", "a.rs"]);
    assert_eq!(sandbox.changed(), (1, worse()), "staged");
    sandbox.git(&["checkout", "--quiet", "-b", "feature"]);
    sandbox.commit();
    assert_eq!(sandbox.changed(), (1, worse()), "committed");
    sandbox.git(&["checkout", "--quiet", "--detach"]);
    assert_eq!(sandbox.changed(), (1, worse()), "detached");
    sandbox.git(&["checkout", "--quiet", "main"]);
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.git(&["rm", "--quiet", "--cached", "a.rs"]);
    sandbox.write("a.rs", &function("f", COMPLEX));
    assert_eq!(sandbox.changed(), (1, worse()), "not in the index");
    sandbox.write(".gitignore", "a.rs\n");
    assert_eq!(sandbox.changed(), (0, vec![]), "ignored");
}

#[test]
fn old_problems_are_not_reported_after_moves_and_renames() {
    let text = format!("{}{}", function("f", COMPLEX), function("g", 1));
    let sandbox = Sandbox::new(&[("src/a b.rs", &text), ("src/ñ.rs", "fn k() {}\n")]);
    sandbox.remove("src/a b.rs");
    sandbox.write("src/deep/c.rs", &text);
    assert_eq!(sandbox.changed(), (0, vec![]), "renamed file");
    sandbox.write("src/deep/c.rs", &function("g", 1));
    sandbox.write(
        "src/ñ.rs",
        &format!("fn k() {{}}\n{}", function("f", COMPLEX)),
    );
    assert_eq!(sandbox.changed(), (0, vec![]), "moved function");
}

#[test]
fn line_ends_change_nothing() {
    let text = function("f", COMPLEX);
    let sandbox = Sandbox::new(&[("a.rs", &text)]);
    sandbox.write("a.rs", &text.replace('\n', "\r\n"));
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.remove("a.rs");
    sandbox.write("b.rs", &text.replace('\n', "\r\n"));
    assert_eq!(sandbox.changed(), (0, vec![]), "also in a renamed file");
    sandbox.git(&["checkout", "--quiet", "--", "a.rs"]);
    sandbox.remove("b.rs");
    for autocrlf in ["true", "input", "false"] {
        sandbox.git(&["config", "core.autocrlf", autocrlf]);
        sandbox.remove("a.rs");
        sandbox.git(&["checkout", "--quiet", "--", "a.rs"]);
        assert_eq!(sandbox.changed(), (0, vec![]), "{autocrlf}");
    }
}

#[test]
fn the_configuration_of_the_base_counts_on_both_sides() {
    let limit = |warn: u32| format!("[metrics.cyclomatic_complexity]\nwarn = {warn}\nerror = 90\n");
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("pierzu.toml", &limit(4))]);
    sandbox.write("pierzu.toml", &limit(50));
    sandbox.write("a.rs", &function("f", 5));
    let (code, found) = sandbox.changed();
    assert_eq!(code, 3, "the edited configuration needs a human");
    let new = "a.rs:1 cyclomatic_complexity new";
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0], new, "a weaker limit hides nothing");
    sandbox.write("a.rs", &function("f", 1));
    sandbox.write("pierzu.toml", "this is not valid");
    assert_eq!(
        sandbox.changed().0,
        2,
        "the change must leave its configuration valid"
    );
    let sandbox = Sandbox::new(&[
        ("a.rs", "fn f() {}\n"),
        ("lib/a.rs", ""),
        ("pierzu.toml", "ignore = [\"lib/\"]\n"),
    ]);
    sandbox.write("lib/a.rs", &function("f", COMPLEX));
    assert_eq!(sandbox.changed(), (0, vec![]), "ignored in the base");
}

#[test]
fn the_path_chooses_what_is_shown() {
    let sandbox = Sandbox::new(&[("a/a.rs", "fn k() {}\n"), ("b/b.rs", "fn k() {}\n")]);
    sandbox.write("a/a.rs", &function("f", COMPLEX));
    let check = |path: &str| {
        let arguments = ["check", path, "--changed-since", "main"];
        results(&pierzu_in(sandbox.path(), &arguments))
    };
    let new = vec!["a/a.rs:1 cyclomatic_complexity new".to_owned()];
    for path in [".", "a", "a/a.rs", "./a", "b/../a"] {
        assert_eq!(check(path), (1, new.clone()), "{path}");
    }
    for path in ["b", "b/b.rs"] {
        assert_eq!(check(path), (0, vec![]), "{path}");
    }
    let inside = pierzu_in(
        &sandbox.path().join("a"),
        &["check", ".", "--changed-since", "main"],
    );
    assert_eq!(results(&inside), (1, new));
    sandbox.write("b/b.rs", &function("f", COMPLEX));
    sandbox.write("a/a.rs", "fn k() {}\n");
    sandbox.commit();
    sandbox.git(&["branch", "base"]);
    sandbox.write("a/a.rs", &function("f", COMPLEX));
    sandbox.write("b/b.rs", "fn k() {}\n");
    let moved = pierzu_in(sandbox.path(), &["check", "a", "--changed-since", "base"]);
    assert_eq!(
        results(&moved),
        (0, vec![]),
        "it comes from the other folder"
    );
}

#[test]
fn what_cannot_be_compared_is_an_error() {
    let outside = TemporaryFolder::new().unwrap();
    std::fs::write(outside.path().join("a.rs"), "fn f() {}\n").unwrap();
    let output = pierzu_in(outside.path(), &["check", ".", "--changed-since", "main"]);
    assert_error(&output, "not a git repository");

    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    for reference in ["no-such-branch", "", "HEAD@{0}", "--all"] {
        let output = sandbox.check(&[&format!("--changed-since={reference}")]);
        assert_error(&output, "cannot compare with");
    }
    let path = pierzu_in(
        sandbox.path(),
        &["check", "missing", "--changed-since", "main"],
    );
    assert_error(&path, "missing");
    sandbox.git(&["checkout", "--quiet", "--orphan", "unrelated"]);
    sandbox.write("b.rs", "fn g() {}\n");
    sandbox.commit();
    assert_error(
        &sandbox.check(&["--changed-since", "main"]),
        "no commit in common",
    );

    let empty = Sandbox::empty();
    for reference in ["HEAD", "main"] {
        assert_error(
            &empty.check(&["--changed-since", reference]),
            "HEAD has no commit yet",
        );
    }
}

#[test]
fn unmerged_files_are_an_error() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.git(&["checkout", "--quiet", "-b", "feature"]);
    sandbox.write("a.rs", "fn g() {}\n");
    sandbox.commit();
    sandbox.git(&["checkout", "--quiet", "main"]);
    sandbox.write("a.rs", "fn h() {}\n");
    sandbox.commit();
    let merge = command("git", sandbox.path())
        .args(["merge", "feature"])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    assert_error(&sandbox.check(&["--changed-since", "main"]), "unmerged");
}

#[test]
fn a_shallow_clone_is_an_error() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.commit();
    let parent = TemporaryFolder::new().unwrap();
    let url = format!("file://{}", sandbox.path().display());
    git_in(
        parent.path(),
        &["clone", "--quiet", "--depth=1", &url, "clone"],
    );
    let clone = parent.path().join("clone");
    let output = pierzu_in(&clone, &["check", ".", "--changed-since", "main"]);
    assert_error(&output, "shallow");
}

const LFS_POINTER: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:0\nsize 12\n";

#[test]
fn files_in_lfs_are_left_out_of_both_sides_and_counted() {
    let sandbox = Sandbox::new(&[("a.rs", LFS_POINTER), ("b.rs", &function("g", COMPLEX))]);
    let left_out = |count: &str| {
        let output = sandbox.check(&["--changed-since", "main"]);
        let line = format!("not compared   {count} in Git LFS\n");
        assert!(stdout(&output).contains(&line), "{output:?}");
        results(&output)
    };
    assert_eq!(left_out("1 file"), (0, vec![]), "not downloaded");
    sandbox.write("a.rs", &LFS_POINTER.replace('\n', "\r\n"));
    assert_eq!(left_out("1 file"), (0, vec![]), "other line ends");
    sandbox.write("a.rs", &function("f", COMPLEX));
    assert_eq!(left_out("1 file"), (0, vec![]), "downloaded");
    sandbox.write("c.rs", LFS_POINTER);
    assert_eq!(left_out("2 files"), (0, vec![]), "a new one");
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["comparison"]["files_in_git_lfs"], 2);
    sandbox.remove("c.rs");
    sandbox.write("b.rs", LFS_POINTER);
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["b.rs".to_owned()]),
        "code with findings moved into LFS is no longer analyzed"
    );
    left_out("2 files");
}

/// A function nested deeper than the safety limit allows.
fn too_deep(name: &str) -> String {
    format!(
        "fn {name}() {{ {}0{} }}\n",
        "(".repeat(1000),
        ")".repeat(1000)
    )
}

const TOO_DEEP: &str = "a.rs: nested more than 1,000 levels deep, not compared\n";

#[test]
fn a_file_over_a_limit_in_the_base_is_left_out_of_both_sides_and_named() {
    let sandbox = Sandbox::new(&[("a.rs", &too_deep("f")), ("b.rs", "fn g() {}\n")]);
    let left_out = || {
        let output = sandbox.check(&["--changed-since", "main"]);
        assert!(stdout(&output).contains(TOO_DEEP), "{output:?}");
        assert!(!stderr(&output).contains("a.rs"), "{output:?}");
        results(&output).0
    };
    assert_eq!(left_out(), 0, "the same");
    sandbox.write(
        "a.rs",
        &format!("{}{}", too_deep("f"), function("h", COMPLEX)),
    );
    assert_eq!(left_out(), 0, "deeper still, with a finding");
    sandbox.write("a.rs", &function("h", COMPLEX));
    assert_eq!(left_out(), 0, "readable now, with a finding");
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["skipped"], serde_json::json!([TOO_DEEP.trim_end()]));
}

#[test]
fn a_file_in_lfs_over_a_limit_is_counted_as_in_lfs() {
    let sandbox = Sandbox::new(&[("a.rs", LFS_POINTER), ("b.rs", "fn g() {}\n")]);
    sandbox.write("a.rs", &too_deep("f"));
    let output = sandbox.check(&["--changed-since", "main"]);
    let text = stdout(&output);
    assert!(
        text.contains("not compared   1 file in Git LFS\n"),
        "{output:?}"
    );
    assert!(!text.contains("levels deep"), "{output:?}");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

/// As Git LFS stores a file: a pointer in the index, whatever the working tree has.
fn store_as_pointer(sandbox: &Sandbox, path: &str) {
    sandbox.write("pointer.txt", LFS_POINTER);
    let blob = sandbox.git(&["hash-object", "-w", "pointer.txt"]);
    let entry = format!("100644,{blob},{path}");
    sandbox.git(&["update-index", "--add", "--cacheinfo", &entry]);
}

#[test]
fn a_file_over_a_limit_with_a_pointer_in_the_index_is_counted_once() {
    let sandbox = Sandbox::new(&[
        ("a.rs", &too_deep("f")),
        (
            "b.rs",
            "fn g() {}
",
        ),
    ]);
    store_as_pointer(&sandbox, "a.rs");
    store_as_pointer(&sandbox, "added.rs");
    sandbox.write("added.rs", &too_deep("h"));
    let output = sandbox.check(&["--changed-since", "main"]);
    let text = stdout(&output);
    assert!(
        text.contains(TOO_DEEP),
        "over the limit of the base: {output:?}"
    );
    assert!(
        text.contains("not compared   1 file in Git LFS\n"),
        "only the added file: {output:?}"
    );
    assert!(!text.contains("added.rs"), "{output:?}");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn a_file_of_another_repository_over_a_limit_is_not_named_nor_counted() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let nested = Sandbox::new(&[("lib.rs", &too_deep("g"))]);
    let vendor = sandbox.path().join("vendor");
    std::fs::rename(nested.path(), &vendor).unwrap();
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    std::fs::rename(&vendor, nested.path()).unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["skipped"], serde_json::json!([]));
    assert_eq!(report["measured"]["share"], 100.0);
}

#[test]
fn code_with_findings_that_goes_over_a_limit_needs_a_human() {
    let sandbox = Sandbox::new(&[("a.rs", &function("f", COMPLEX)), ("b.rs", "fn g() {}\n")]);
    sandbox.write(
        "a.rs",
        &format!("{}{}", function("f", COMPLEX), too_deep("h")),
    );
    let output = sandbox.check(&["--changed-since", "main"]);
    let text = stdout(&output);
    let for_a_human = "a.rs: needs a human: nested more than 1,000 levels deep now, so it is not analyzed any more";
    assert_eq!(needs_human_text(&sandbox), [for_a_human], "{output:?}");
    assert!(text.contains(TOO_DEEP), "{output:?}");
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    sandbox.write("b.rs", &format!("fn g() {{}}\n{}", too_deep("h")));
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["a.rs".to_owned(), "b.rs".to_owned()]),
        "without findings in the base too: its tests can be gone"
    );
}

#[test]
fn a_change_whose_only_file_goes_over_a_limit_measures_nothing() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write("a.rs", &too_deep("f"));
    let output = sandbox.check(&["--changed-since", "main", "--min-coverage", "90"]);
    assert!(
        stderr(&output).contains("below the minimum 90"),
        "{output:?}"
    );
    let output = pierzu_in(sandbox.path(), &["check", "a.rs"]);
    assert_error(
        &output,
        "a.rs: no Rust or C++ files to analyze under the safety limits",
    );
}

/// Git LFS writes the code into the working tree and the pointer into the index.
#[test]
fn files_in_lfs_that_git_downloaded_are_left_out_also_after_a_rename() {
    let sandbox = Sandbox::new(&[("a.rs", LFS_POINTER), ("b.rs", "fn f() {}\n")]);
    sandbox.git(&["mv", "a.rs", "renamed.rs"]);
    sandbox.write("renamed.rs", &function("f", COMPLEX));
    store_as_pointer(&sandbox, "added.rs");
    sandbox.write("added.rs", &function("g", COMPLEX));
    let output = sandbox.check(&["--changed-since", "main"]);
    assert!(
        stdout(&output).contains("not compared   2 files in Git LFS\n"),
        "{output:?}"
    );
    assert_eq!(results(&output), (0, vec![]));
}

#[test]
fn a_folder_of_files_in_lfs_is_still_code_of_the_project() {
    let sandbox = Sandbox::new(&[("assets/a.rs", LFS_POINTER), ("b.rs", "fn f() {}\n")]);
    git_in(&sandbox.path().join("assets"), &["init", "--quiet"]);
    sandbox.write("assets/new.rs", &function("f", COMPLEX));
    let new = vec!["assets/new.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(sandbox.changed(), (1, new), "`git init` hides nothing");
    std::fs::remove_dir_all(sandbox.path().join("assets")).unwrap();
    let output = pierzu_in(
        sandbox.path(),
        &["check", "assets", "--changed-since", "main"],
    );
    assert_eq!(output.status.code(), Some(0), "deleted: {output:?}");
}

#[test]
fn code_that_starts_like_a_pointer_is_compared() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let header = LFS_POINTER.split_inclusive('\n').next().unwrap();
    sandbox.write("a.rs", &format!("{header}{}", function("f", COMPLEX)));
    assert_eq!(
        sandbox.changed().0,
        1,
        "not a pointer without its `oid` line"
    );
    let long = format!("{LFS_POINTER}{}", "// padding\n".repeat(100));
    sandbox.write("a.rs", &format!("{long}{}", function("f", COMPLEX)));
    assert_eq!(sandbox.changed().0, 1, "too long for a pointer");
}

#[test]
fn files_in_lfs_of_another_repository_are_not_counted() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let nested = Sandbox::new(&[("lib.rs", LFS_POINTER)]);
    let vendor = sandbox.path().join("vendor");
    std::fs::rename(nested.path(), &vendor).unwrap();
    let output = sandbox.check(&["--changed-since", "main"]);
    std::fs::rename(&vendor, nested.path()).unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(!stdout(&output).contains("LFS"), "{output:?}");
}

#[test]
fn without_files_in_lfs_the_report_does_not_name_it() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let output = sandbox.check(&["--changed-since", "main"]);
    assert!(!stdout(&output).contains("LFS"), "{output:?}");
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["comparison"]["files_in_git_lfs"], 0);
}

#[test]
fn only_files_in_lfs_below_the_path_are_counted() {
    let sandbox = Sandbox::new(&[
        ("a/a.rs", LFS_POINTER),
        ("b/b.rs", LFS_POINTER),
        ("b/c.rs", "fn f() {}\n"),
    ]);
    for folder in ["a", "b"] {
        let output = pierzu_in(
            sandbox.path(),
            &["check", folder, "--changed-since", "main"],
        );
        assert_eq!(output.status.code(), Some(0), "{folder}: {output:?}");
        let text = stdout(&output);
        assert!(
            text.contains("not compared   1 file in Git LFS\n"),
            "{output:?}"
        );
    }
}

#[test]
fn submodules_and_links_are_left_out() {
    let library = Sandbox::new(&[("lib.rs", &function("f", COMPLEX))]);
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let url = library.path().to_str().unwrap();
    sandbox.git(&["submodule", "--quiet", "add", url, "deps/library"]);
    assert_eq!(
        sandbox.changed(),
        (0, vec![]),
        "a submodule that the change adds"
    );
    sandbox.commit();
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.write("deps/other.rs", &function("g", COMPLEX));
    let new = vec!["deps/other.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(sandbox.changed(), (1, new), "beside it");

    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("target.txt", "a.rs")]);
    let blob = sandbox.git(&["hash-object", "-w", "target.txt"]);
    let entry = format!("120000,{blob},link.rs");
    sandbox.git(&["update-index", "--add", "--cacheinfo", &entry]);
    sandbox.write("link.rs", "a.rs");
    assert_eq!(
        sandbox.changed(),
        (0, vec![]),
        "a link that is checked out as a file"
    );
}

#[test]
fn a_worktree_is_compared_like_the_repository() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let parent = TemporaryFolder::new().unwrap();
    let worktree = parent.path().join("tree");
    sandbox.git(&["worktree", "add", "--quiet", worktree.to_str().unwrap()]);
    std::fs::write(worktree.join("a.rs"), function("f", COMPLEX)).unwrap();
    let output = pierzu_in(&worktree, &["check", ".", "--changed-since", "main"]);
    let new = vec!["a.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(results(&output), (1, new));
}

#[test]
fn a_project_without_source_files_is_compared_like_any_other() {
    let sandbox = Sandbox::new(&[("readme.md", "text\n")]);
    assert_eq!(sandbox.changed(), (0, vec![]), "none at all");
    sandbox.write("a.rs", &function("f", COMPLEX));
    let new = vec!["a.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(sandbox.changed(), (1, new), "the first file");
    sandbox.commit();
    sandbox.remove("a.rs");
    assert_eq!(sandbox.changed(), (0, vec![]), "the last file");
}

#[test]
fn unit_names_and_build_output_are_the_same_on_both_sides() {
    let sandbox = Sandbox::new(&[
        ("crates/x/Cargo.toml", "[package]\nname = \"x\"\n"),
        ("crates/x/src/lib.rs", &function("f", COMPLEX)),
        (
            "out/CACHEDIR.TAG",
            "Signature: 8a477f597d28d172789f06886806bc55",
        ),
        ("out/a.rs", &function("g", COMPLEX)),
        (".gitignore", "ignored/\n"),
    ]);
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.write("crates/x/src/lib.rs", &function("f", COMPLEX + 1));
    sandbox.write("out/a.rs", &function("g", COMPLEX + 1));
    let worse = vec!["crates/x/src/lib.rs:1 cyclomatic_complexity was 11".to_owned()];
    assert_eq!(sandbox.changed(), (1, worse));
}

#[test]
fn code_that_the_base_does_not_analyze_excuses_nothing() {
    let tag = "Signature: 8a477f597d28d172789f06886806bc55";
    for (marker, text) in [(".gitignore", "out/\n"), ("out/CACHEDIR.TAG", tag)] {
        let sandbox = Sandbox::empty();
        sandbox.write(marker, text);
        sandbox.write("out/a.rs", &function("f", COMPLEX));
        sandbox.write("b.rs", "fn k() {}\n");
        sandbox.git(&["add", "--force", "--all", "."]);
        sandbox.git(&["commit", "--quiet", "-m", "base"]);
        sandbox.remove("out/a.rs");
        sandbox.write("b.rs", &function("f", COMPLEX));
        let new = vec!["b.rs:1 cyclomatic_complexity new".to_owned()];
        assert_eq!(sandbox.changed(), (1, new), "{marker}");
    }
}

#[test]
fn a_crate_is_a_crate_on_both_sides() {
    let file = |tail: &str| format!("#![allow(dead_code)]\n#![allow(unused)]\nfn f() {{}}\n{tail}");
    let sandbox = Sandbox::new(&[
        ("crates/x/Cargo.toml", "[package]\nname = \"x\"\n"),
        ("crates/x/src/lib.rs", &file("")),
        (
            "crates/x/tests/it.rs",
            &format!("{}mod m;\n", function("helper", COMPLEX)),
        ),
    ]);
    sandbox.write("crates/x/src/lib.rs", &file("fn g() {}\n"));
    sandbox.write(
        "crates/x/tests/it.rs",
        &format!("{}mod n;\n", function("helper", COMPLEX)),
    );
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
fn a_file_that_cannot_be_read_is_an_error() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("b.rs", "fn g() {}\n")]);
    let path = sandbox.path().join("b.rs");
    let _locked = lock(&path);
    if std::fs::read(&path).is_ok() {
        return; // A user for whom no file is locked.
    }
    assert_error(&sandbox.check(&["--changed-since", "main"]), "b.rs");
}

#[cfg(windows)]
fn lock(path: &Path) -> std::fs::File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.read(true).share_mode(0).open(path).unwrap()
}

#[cfg(unix)]
fn lock(path: &Path) -> std::fs::File {
    use std::os::unix::fs::PermissionsExt;
    let file = std::fs::File::open(path).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).unwrap();
    file
}

#[test]
fn a_file_that_cannot_be_read_in_another_repository_is_left_out() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let nested = sandbox.path().join("deps/lib");
    std::fs::create_dir_all(&nested).unwrap();
    git_in(&nested, &["init", "--quiet"]);
    std::fs::write(nested.join("x.rs"), "fn x() {}\n").unwrap();
    let _locked = lock(&nested.join("x.rs"));
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
fn a_repository_whose_files_are_elsewhere_is_an_error() {
    let outer = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let inner = outer.path().join("inner");
    std::fs::create_dir(&inner).unwrap();
    git_in(&inner, &["init", "--quiet", "--initial-branch=main"]);
    git_in(&inner, &["config", "core.worktree", "../.."]);
    let output = pierzu_in(&inner, &["check", ".", "--changed-since", "main"]);
    assert_error(&output, "the root of the repository");
}

#[test]
#[cfg(unix)]
fn a_link_to_the_repository_is_the_repository() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write("a.rs", &function("f", COMPLEX));
    let parent = TemporaryFolder::new().unwrap();
    let link = parent.path().join("link");
    std::os::unix::fs::symlink(sandbox.path(), &link).unwrap();
    let path = link.to_str().unwrap();
    let output = pierzu_in(parent.path(), &["check", path, "--changed-since", "main"]);
    let new = vec!["a.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(results(&output), (1, new));
}

const EXPORT_HEADER: &str =
    "#ifdef _WIN32\n#define MYLIB_API __declspec(dllexport)\n#else\n#define MYLIB_API\n#endif\n";
const EXPORTED: &str = "#include \"export.h\"\nMYLIB_API int mylib_version(void);\nclass MYLIB_API Sink {\npublic:\n    int run() { return 1; }\n};\n";
const FOUND: &str = "\nexport macros  MYLIB_API\n";

#[test]
fn a_change_that_adds_an_export_macro_reads_its_uses() {
    let sandbox = Sandbox::new(&[("src/a.cpp", "int f() { return 1; }\n")]);
    sandbox.write("src/export.h", EXPORT_HEADER);
    sandbox.write("src/api.h", EXPORTED);
    let output = sandbox.check(&["--changed-since", "main"]);
    assert_eq!(results(&output), (0, vec![]));
    assert!(stdout(&output).ends_with(FOUND), "{}", stdout(&output));
    sandbox.commit();
    assert_eq!(sandbox.changed(), (0, vec![]));
    let text = stdout(&sandbox.check(&["--changed-since", "main"]));
    assert!(text.ends_with(FOUND), "{text}");
}

#[test]
fn export_macros_come_from_the_definitions_of_both_sides() {
    let sandbox = Sandbox::new(&[("src/export.h", EXPORT_HEADER)]);
    sandbox.write("src/api.h", EXPORTED);
    let output = sandbox.check(&["--changed-since", "main"]);
    assert_eq!(results(&output), (0, vec![]), "the first use is read");
    assert!(stdout(&output).ends_with(FOUND), "{}", stdout(&output));
    sandbox.commit();
    sandbox.write(
        "src/legacy.h",
        "#define MYLIB_API extern\nMYLIB_API int legacy(void);\n",
    );
    let output = sandbox.check(&["--changed-since", "main"]);
    let new = vec!["src/legacy.h:2 unreadable_code new".to_owned()];
    assert_eq!(
        results(&output),
        (1, new),
        "another definition in the change leaves the name out of both sides"
    );
    assert!(!stdout(&output).contains("export macros"));
}

#[test]
fn a_file_that_cannot_be_read_stops_finding_export_macros() {
    let sandbox = Sandbox::new(&[("src/export.h", EXPORT_HEADER), ("src/api.h", EXPORTED)]);
    sandbox.write("tools/other.cpp", "int g() { return 2; }\n");
    let found = || stdout(&sandbox.check(&[])).ends_with(FOUND);
    assert!(found());
    let path = sandbox.path().join("tools/other.cpp");
    let _locked = lock(&path);
    if std::fs::read(&path).is_ok() {
        return; // A user for whom no file is locked.
    }
    let output = pierzu_in(&sandbox.path().join("src"), &["check", "."]);
    assert!(
        !stdout(&output).contains("export macros"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn more_unreadable_code_fails_and_has_no_value() {
    let broken = "fn f() {}\nfn ( {\n";
    let sandbox = Sandbox::new(&[("a.rs", broken)]);
    assert_eq!(sandbox.changed(), (0, vec![]));
    sandbox.write("a.rs", &format!("{broken}\nfn ) {{\n"));
    let worse = vec!["a.rs:2 unreadable_code more than before".to_owned()];
    assert_eq!(sandbox.changed(), (1, worse));
}

#[test]
fn more_unreadable_code_in_test_code_is_only_shown() {
    let sandbox = Sandbox::new(&[("src/a.rs", "fn f() {}\n"), ("tests/t.rs", "fn t() {}\n")]);
    sandbox.write("tests/t.rs", "fn t() {}\nfn ( {\n");
    let shown = vec!["tests/t.rs:2 unreadable_code new".to_owned()];
    assert_eq!(sandbox.changed(), (0, shown), "a test file");
    let module = "fn f() {}\n#[cfg(test)]\nmod tests {\n    fn ( {\n}\n";
    sandbox.write("src/a.rs", module);
    assert_eq!(
        sandbox.changed().0,
        1,
        "a test module in a file with production code"
    );
}

#[test]
fn a_broken_test_module_does_not_make_production_code_test_code() {
    let source =
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n\npub fn prod(a: u8) {}\n";
    let sandbox = Sandbox::new(&[("src/lib.rs", source)]);
    let broken = source.replacen("}\n\npub fn prod(a: u8) {}", "\npub fn prod(a: u8) {}", 1);
    let broken = broken.replace("pub fn prod(a: u8) {}", &function("prod", COMPLEX));
    sandbox.write("src/lib.rs", &broken);
    let (code, lines) = sandbox.changed();
    assert_eq!(code, 1, "{lines:?}");
    assert!(
        lines.iter().any(|line| line.contains("unreadable_code")),
        "{lines:?}"
    );
    let only_tests = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
    let sandbox = Sandbox::new(&[("src/lib.rs", only_tests)]);
    let broken = only_tests.trim_end().trim_end_matches('}').to_owned();
    sandbox.write("src/lib.rs", &(broken + &function("prod", COMPLEX)));
    assert_eq!(sandbox.changed().0, 1, "a file of tests alone before");
    let sandbox = Sandbox::new(&[("src/lib.rs", "pub fn f() {}\n")]);
    let hidden = format!("#![cfg(test)]\nfn ( {{\n{}", function("prod", COMPLEX));
    sandbox.write("src/lib.rs", &hidden);
    assert_eq!(
        sandbox.changed().0,
        1,
        "a test file by its code, not by its path"
    );
}

#[test]
fn a_test_deleted_while_another_test_file_becomes_unreadable_needs_a_human() {
    let tests = |names: &[&str]| -> String {
        names
            .iter()
            .map(|name| format!("#[test]\nfn {name}() {{}}\n"))
            .collect()
    };
    let sandbox = Sandbox::new(&[
        ("src/a.rs", "fn f() {}\n"),
        ("tests/a.rs", &tests(&["one", "two"])),
        ("tests/b.rs", &tests(&["three", "four"])),
    ]);
    sandbox.write(
        "tests/a.rs",
        &format!("{}fn ( {{\n", tests(&["one", "two"])),
    );
    sandbox.write("tests/b.rs", &tests(&["three"]));
    assert_eq!(needs_human(&sandbox), (3, vec!["tests/b.rs:4".to_owned()]));
}

#[test]
fn unreadable_test_code_that_becomes_production_code_fails() {
    let sandbox = Sandbox::new(&[("src/a.rs", "fn f() {}\n"), ("tests/t.rs", "fn ( {\n")]);
    sandbox.git(&["mv", "tests/t.rs", "src/t.rs"]);
    assert_eq!(sandbox.changed().0, 1);
}

#[test]
fn fewer_tests_in_a_test_file_that_the_parser_reads_less_of_need_a_human() {
    let tests = "#[test]\nfn one() {}\n#[test]\nfn two() {}\n";
    let sandbox = Sandbox::new(&[("src/a.rs", "fn f() {}\n"), ("tests/t.rs", tests)]);
    sandbox.write("tests/t.rs", "#[test]\nfn one() {}\nfn ( {\n");
    assert_eq!(needs_human(&sandbox), (3, vec!["tests/t.rs".to_owned()]));
}

#[test]
fn the_path_can_be_written_in_another_way() {
    let sandbox = Sandbox::new(&[("Engine/a.rs", "fn k() {}\n")]);
    sandbox.write("Engine/a.rs", &function("f", COMPLEX));
    let new = vec!["Engine/a.rs:1 cyclomatic_complexity new".to_owned()];
    let check = |path: &str| {
        let arguments = ["check", path, "--changed-since", "main"];
        pierzu_in(sandbox.path(), &arguments)
    };
    for path in ["engine", "ENGINE/A.rs"] {
        if sandbox.path().join(path).exists() {
            assert_eq!(results(&check(path)), (1, new.clone()), "{path}");
        } else {
            assert_error(&check(path), path);
        }
    }
    let absolute = sandbox.path().join("Engine");
    assert_eq!(results(&check(absolute.to_str().unwrap())), (1, new));
}

#[test]
fn a_path_without_code_is_an_error() {
    let sandbox = Sandbox::new(&[
        ("src/a.rs", "fn f() {}\n"),
        ("docs/a.md", "text\n"),
        ("readme.md", ""),
    ]);
    let check = |path: &str| pierzu_in(sandbox.path(), &["check", path, "--changed-since", "main"]);
    let deleted = Sandbox::new(&[("engine/a.rs", "fn f() {}\n"), ("b.rs", "fn g() {}\n")]);
    deleted.git(&["rm", "-r", "--quiet", "engine"]);
    let output = pierzu_in(
        deleted.path(),
        &["check", "engine", "--changed-since", "main"],
    );
    assert_eq!(
        results(&output),
        (0, vec![]),
        "a folder that the change deleted"
    );
    for path in ["docs", "readme.md"] {
        assert_error(&check(path), "no Rust or C++ files");
    }
    sandbox.write("src/b.rs", "fn g() {}\n");
    sandbox.remove("src/a.rs");
    sandbox.remove("src/b.rs");
    assert_eq!(
        results(&check("src")),
        (0, vec![]),
        "the last file of the folder is deleted"
    );
}

#[test]
fn other_repositories_in_the_folder_are_left_out() {
    let sandbox = Sandbox::new(&[("src/a.rs", "fn f() {}\n")]);
    sandbox.git(&["branch", "other"]);
    sandbox.git(&["worktree", "add", "--quiet", "tree", "other"]);
    sandbox.write("tree/src/a.rs", &function("f", COMPLEX));
    assert_eq!(sandbox.changed(), (0, vec![]), "a worktree");
    let library = Sandbox::new(&[("lib.rs", &function("f", COMPLEX))]);
    sandbox.git(&[
        "clone",
        "--quiet",
        library.path().to_str().unwrap(),
        "deps/library",
    ]);
    assert_eq!(sandbox.changed(), (0, vec![]), "a clone");
    sandbox.write("src/a.rs", &function("f", COMPLEX));
    sandbox.git(&["init", "--quiet", "src"]);
    let new = vec!["src/a.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(
        sandbox.changed(),
        (1, new),
        "it hides no code of the project"
    );
}

#[test]
fn a_folder_that_only_the_change_has_can_be_asked_for() {
    let sandbox = Sandbox::new(&[("src/a.rs", "fn f() {}\n")]);
    sandbox.write("new/b.rs", &function("g", COMPLEX));
    let output = pierzu_in(sandbox.path(), &["check", "new", "--changed-since", "main"]);
    let new = vec!["new/b.rs:1 cyclomatic_complexity new".to_owned()];
    assert_eq!(results(&output), (1, new));
}

#[test]
fn a_folder_of_the_base_that_becomes_a_submodule_is_left_out() {
    let library = Sandbox::new(&[("lib.rs", &function("f", COMPLEX))]);
    let sandbox = Sandbox::new(&[("lib/a.rs", "fn f() {}\n"), ("b.rs", "fn g() {}\n")]);
    sandbox.git(&["rm", "-r", "--quiet", "lib"]);
    let url = library.path().to_str().unwrap();
    sandbox.git(&["submodule", "--quiet", "add", url, "lib"]);
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
#[cfg(any(windows, target_os = "macos"))]
fn a_link_is_found_with_the_case_of_the_disk() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("target.txt", "a.rs")]);
    let blob = sandbox.git(&["hash-object", "-w", "target.txt"]);
    let entry = format!("120000,{blob},Link.rs");
    sandbox.git(&["update-index", "--add", "--cacheinfo", &entry]);
    sandbox.write("link.rs", &function("g", COMPLEX));
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
fn a_submodule_is_found_with_the_case_of_the_disk() {
    let library = Sandbox::new(&[("lib.rs", &function("f", COMPLEX))]);
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.git(&[
        "submodule",
        "--quiet",
        "add",
        library.path().to_str().unwrap(),
        "Deps/library",
    ]);
    let (from, to) = (sandbox.path().join("Deps"), sandbox.path().join("between"));
    std::fs::rename(&from, &to).unwrap();
    std::fs::rename(&to, sandbox.path().join("deps")).unwrap();
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
fn a_clone_is_shown_where_the_change_wrote_it() {
    let lines = (0..9).map(|n| format!("    let a{n} = call{n}(x, y, z);\n"));
    let copy = |name: &str| format!("fn {name}() {{\n{}}}\n", lines.clone().collect::<String>());
    let sandbox = Sandbox::new(&[
        ("a/a.rs", "fn k() {}\n"),
        ("b/b.rs", "fn k() {}\n"),
        ("c/c.rs", &copy("h")),
    ]);
    sandbox.write("a/a.rs", &copy("f"));
    sandbox.write("b/b.rs", &copy("g"));
    let check = |path: &str| {
        results(&pierzu_in(
            sandbox.path(),
            &["check", path, "--changed-since", "main"],
        ))
    };
    let at = |place: &str| (1, vec![format!("{place}:1 exact_clones new")]);
    assert_eq!(check("."), at("a/a.rs"));
    assert_eq!(check("a"), at("a/a.rs"));
    assert_eq!(check("b"), at("b/b.rs"));
    assert_eq!(check("c"), (0, vec![]), "the old one");
}

#[test]
fn a_temporary_folder_inside_the_project_is_an_error() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let inside = sandbox.path().join("scratch");
    std::fs::create_dir(&inside).unwrap();
    let before = contents(sandbox.path());
    let other_case = PathBuf::from(inside.to_str().unwrap().to_uppercase());
    for temporary in [&inside, &other_case] {
        if !temporary.exists() {
            continue;
        }
        let output = command(env!("CARGO_BIN_EXE_pierzu"), sandbox.path())
            .envs([
                ("TMPDIR", temporary),
                ("TEMP", temporary),
                ("TMP", temporary),
            ])
            .args(["check", ".", "--changed-since", "main"])
            .output()
            .unwrap();
        assert_error(&output, "is inside the project");
    }
    assert_unchanged(&before, &contents(sandbox.path()), "");
}

#[test]
fn a_configuration_of_the_base_that_is_not_valid_is_named() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("pierzu.toml", "[metrics.old]\n")]);
    sandbox.write("pierzu.toml", "# the same settings\n[metrics.old]\n");
    let output = sandbox.check(&["--changed-since", "main"]);
    assert_error(&output, "pierzu: pierzu.toml: unknown metric");
    assert!(stderr(&output).contains("in the base"), "{output:?}");
}

#[test]
fn a_change_that_corrects_the_configuration_of_the_base_uses_the_defaults() {
    let sandbox = Sandbox::new(&[
        ("a.rs", &function("f", COMPLEX)),
        ("pierzu.toml", "[metrics.old]\n"),
    ]);
    let corrected = "[metrics.cyclomatic_complexity]\nwarn = 90\nerror = 99\n";
    for (what, change) in [("changed", Some(corrected)), ("is deleted", None)] {
        match change {
            Some(text) => sandbox.write("pierzu.toml", text),
            None => sandbox.remove("pierzu.toml"),
        }
        sandbox.write("a.rs", &function("f", COMPLEX + 1));
        let text = stdout(&sandbox.check(&["--changed-since", "main"]));
        assert!(
            text.contains("a.rs\n  1  warning  cyclomatic_complexity"),
            "{what}: the defaults count, not the change's thresholds: {text}"
        );
        assert_eq!(
            needs_human_text(&sandbox),
            [format!(
                "pierzu.toml: needs a human: it {what}; Pierzu cannot read it in the commit in common, so both sides use the default \
                 settings; it counts from the next comparison, once it is on the reference"
            )],
        );
        assert_eq!(needs_human(&sandbox).0, 3, "{what}");
    }
}

#[test]
fn a_change_that_leaves_the_configuration_not_valid_is_named() {
    for base in ["[metrics.old]\n", ""] {
        let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("pierzu.toml", base)]);
        sandbox.write("pierzu.toml", "ignored_macros = [\"API\"]\n");
        let output = sandbox.check(&["--changed-since", "main"]);
        assert_error(&output, "pierzu.toml: TOML parse error");
        let error = stderr(&output);
        assert!(error.contains("unknown field `ignored_macros`"), "{error}");
        assert!(!error.contains("in the base"), "{error}");
    }
}

#[test]
fn the_json_report_has_the_status_and_the_value_in_the_base() {
    let sandbox = Sandbox::new(&[("a.rs", &function("f", COMPLEX))]);
    let base = sandbox.git(&["rev-parse", "HEAD"]);
    sandbox.write("a.rs", &function("f", COMPLEX + 2));
    sandbox.write("b.rs", "fn g(x: Option<u8>) { x.expect(\"it\"); }\n");
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    assert_eq!(output.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["version"], 14);
    assert_eq!(report["export_macros"], serde_json::json!([]));
    let comparison = &report["comparison"];
    assert_eq!(comparison["reference"], "main");
    assert_eq!(comparison["base"], base.as_str());
    let counts =
        ["new", "worse", "failing", "information"].map(|key| comparison[key].as_u64().unwrap());
    assert_eq!(counts, [1, 1, 1, 1]);
    let findings = report["findings"].as_array().unwrap();
    let fields = |at: usize| {
        let finding = &findings[at];
        (
            finding["file"].as_str().unwrap(),
            finding["status"].as_str().unwrap(),
            finding["base_value"].as_f64(),
        )
    };
    assert_eq!(fields(0), ("a.rs", "worse", Some(11.0)));
    assert_eq!(fields(1), ("b.rs", "new", None));
    assert_eq!(findings[0]["fingerprint"].as_str().unwrap().len(), 40);
    assert_eq!(report["needs_human"], serde_json::json!([]));
    assert!(report.get("summary").is_none());
    let text = String::from_utf8(output.stdout).unwrap();
    let order =
        ["\"fingerprint\"", "\"status\"", "\"base_value\""].map(|key| text.find(key).unwrap());
    assert!(
        order.is_sorted(),
        "the fields of a finding come first, the comparison after: {text}"
    );
}

/// Where the changes that need a human are (`file` or `file:line`), and the exit code.
fn needs_human(sandbox: &Sandbox) -> (i32, Vec<String>) {
    let (code, changes) = needs_human_changes(sandbox);
    (code, changes.into_iter().map(|(place, _)| place).collect())
}

/// `file:line` (or `file` for the whole file) and the message of each change that a person has to look at, from the JSON
/// report.
fn needs_human_changes(sandbox: &Sandbox) -> (i32, Vec<(String, String)>) {
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let changes = report["needs_human"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            let line = match change["line"].as_u64().unwrap() {
                0 => String::new(),
                line => format!(":{line}"),
            };
            let file = change["file"].as_str().unwrap();
            let message = change["message"].as_str().unwrap().to_owned();
            (format!("{file}{line}"), message)
        });
    (output.status.code().unwrap(), changes.collect())
}

#[test]
fn a_suppression_more_needs_a_human() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("b.rs", "fn g() {}\n")]);
    let ignore = "// pierzu-ignore cyclomatic_complexity: generated\n";
    sandbox.write("a.rs", &format!("{ignore}fn f() {{}}\n"));
    assert_eq!(needs_human(&sandbox), (3, vec!["a.rs:1".to_owned()]));
    let text = String::from_utf8(sandbox.check(&["--changed-since", "main"]).stdout).unwrap();
    assert!(text.contains("a `pierzu-ignore` comment more"), "{text}");
    sandbox.commit();
    sandbox.write("a.rs", "fn f() {}\n");
    sandbox.write("b.rs", &format!("{ignore}fn g() {{}}\n"));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "it moved");
    sandbox.write("b.rs", "#[allow(dead_code)]\nfn g() {}\n");
    let other = pierzu_in(
        sandbox.path(),
        &["check", "a.rs", "--changed-since", "main"],
    );
    assert_eq!(
        other.status.code(),
        Some(0),
        "only what is below the path counts"
    );
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["b.rs:1".to_owned()]),
        "a lint is switched off"
    );
}

#[test]
fn findings_and_a_change_for_a_human_exit_with_3() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write(
        "a.rs",
        &format!("#[allow(dead_code)]\n{}", function("f", COMPLEX)),
    );
    let output = sandbox.check(&["--changed-since", "main"]);
    assert_eq!(output.status.code(), Some(3));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("cyclomatic_complexity"), "{text}");
    assert!(
        text.contains("1 change that a person has to look at"),
        "{text}"
    );
}

#[test]
fn fewer_tests_and_more_skipped_ones_need_a_human() {
    let tests = |names: &[&str], skipped: &str| {
        let tests: String = names
            .iter()
            .map(|name| format!("    #[test]\n    {skipped}fn {name}() {{ f(); }}\n"))
            .collect();
        format!("fn f() {{}}\n#[cfg(test)]\nmod tests {{\n{tests}}}\n")
    };
    let sandbox = Sandbox::new(&[("a.rs", &tests(&["one", "two"], ""))]);
    sandbox.write("a.rs", &tests(&["one"], ""));
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["a.rs:7".to_owned()]),
        "two is gone"
    );
    sandbox.write("a.rs", &tests(&["one", "renamed"], ""));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "renamed");
    sandbox.write("a.rs", &tests(&["one", "two"], "#[ignore]\n    "));
    let (code, lines) = needs_human(&sandbox);
    assert_eq!((code, lines.len()), (3, 2), "skipped");
}

#[test]
fn a_deleted_cpp_test_needs_a_human() {
    let tests = |names: &[&str]| -> String {
        let tests = names
            .iter()
            .map(|name| format!("TEST(Math, {name}) {{ EXPECT_EQ(1, 1); }}\n"));
        tests.collect()
    };
    let cases = |names: &[&str]| -> String {
        names
            .iter()
            .map(|name| format!("TEST_CASE(\"{name}\") {{ CHECK(1); }}\n"))
            .collect()
    };
    let sandbox = Sandbox::new(&[
        ("tests/math_test.cpp", &tests(&["Adds", "Two"])),
        ("tests/c_test.cpp", &cases(&["one", "two"])),
    ]);
    assert_eq!(needs_human(&sandbox), (0, vec![]));
    sandbox.write("tests/math_test.cpp", &tests(&["Adds"]));
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["tests/math_test.cpp:2".to_owned()])
    );
    sandbox.write("tests/math_test.cpp", &tests(&["Adds", "Renamed"]));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "renamed");
    sandbox.write("tests/c_test.cpp", &cases(&["one"]));
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["tests/c_test.cpp:2".to_owned()])
    );
}

#[test]
fn a_test_that_is_switched_off_or_is_a_helper_counts_as_it_should() {
    let rust = |two: &str| {
        format!(
            "fn f() {{}}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn one() {{ f(); }}\n{two}    fn helper() {{}}\n}}\n"
        )
    };
    let sandbox = Sandbox::new(&[("a.rs", &rust("    #[test]\n    fn two() { f(); }\n"))]);
    for off in [
        "    fn two() { f(); }\n",
        "    #[test]\n    #[cfg(any())]\n    fn two() { f(); }\n",
    ] {
        sandbox.write("a.rs", &rust(off));
        assert_eq!(needs_human(&sandbox).0, 3, "{off}");
    }
    sandbox.write(
        "a.rs",
        &rust("    #[test]\n    fn two() { f(); }\n").replace("    fn helper() {}\n", ""),
    );
    assert_eq!(needs_human(&sandbox), (0, vec![]), "a helper is no test");
    let cpp = |two: &str| format!("TEST(Math, Adds) {{ EXPECT_EQ(1, 1); }}\n{two}");
    let sandbox = Sandbox::new(&[(
        "tests/math_test.cpp",
        &cpp("TEST(Math, Two) { EXPECT_EQ(2, 2); }\n"),
    )]);
    for off in [
        "void Two() { EXPECT_EQ(2, 2); }\n",
        "#if 0\nTEST(Math, Two) { EXPECT_EQ(2, 2); }\n#endif\n",
    ] {
        sandbox.write("tests/math_test.cpp", &cpp(off));
        assert_eq!(needs_human(&sandbox).0, 3, "{off}");
    }
    let sections = |inner: &str| format!("TEST_CASE(\"f\") {{\n{inner}}}\n");
    let sandbox = Sandbox::new(&[(
        "tests/f_test.cpp",
        &sections("SECTION(\"a\") { CHECK(1); }\nSECTION(\"b\") { CHECK(2); }\n"),
    )]);
    sandbox.write(
        "tests/f_test.cpp",
        &sections("SECTION(\"a and b\") { CHECK(1); CHECK(2); }\n"),
    );
    assert_eq!(needs_human(&sandbox), (0, vec![]), "sections are no tests");
}

#[test]
fn a_test_that_the_parser_no_longer_reads_is_not_gone() {
    let cases = "TEST_CASE(\"a\", \"[x]\") { CHECK(1); }\nTEST_CASE(\"b\") { CHECK(2); }\n";
    let sandbox = Sandbox::new(&[("tests/a_test.cpp", cases)]);
    let typed = "TEMPLATE_TEST_CASE(\"t\", \"[x]\", int, float) { h(); }\n";
    sandbox.write("tests/a_test.cpp", &format!("{typed}{cases}"));
    let output = sandbox.check(&["--changed-since", "main"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("they cannot be counted"), "{text}");
    assert!(!text.contains("is gone"), "{text}");
}

#[test]
fn line_ends_change_no_skipped_test() {
    let test =
        |end: &str| format!("TEST(A, B) {{{end}  GTEST_SKIP(){end}  << \"why\";{end}}}{end}");
    let sandbox = Sandbox::new(&[("tests/a_test.cpp", &test("\n"))]);
    sandbox.write("tests/a_test.cpp", &test("\r\n"));
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

#[test]
fn a_test_that_moves_to_another_module_is_not_removed() {
    let tests = |names: &[&str]| -> String {
        let tests: String = names
            .iter()
            .map(|name| format!("    #[test]\n    fn {name}() {{ f(); }}\n"))
            .collect();
        format!("fn f() {{}}\n#[cfg(test)]\nmod tests {{\n{tests}}}\n")
    };
    let sandbox = Sandbox::new(&[("a.rs", &tests(&["one", "two"])), ("b.rs", "fn g() {}\n")]);
    sandbox.write("a.rs", "fn f() {}\n");
    sandbox.write("b.rs", &tests(&["one"]).replace("fn f()", "fn g()"));
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["a.rs:7".to_owned()]),
        "only two is gone"
    );
}

#[test]
fn a_test_written_in_a_comment_of_production_code_is_not_skipped() {
    let sandbox = Sandbox::new(&[("src/a.rs", "fn f() {}\n")]);
    sandbox.write("src/a.rs", "fn f() {}\n// #[test]\n// fn old() { f(); }\n");
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

/// `file:line: needs a human: message` for each change that a person has to look at.
fn needs_human_text(sandbox: &Sandbox) -> Vec<String> {
    let changes = needs_human_changes(sandbox).1.into_iter();
    let line = |(place, message)| format!("{place}: needs a human: {message}");
    changes.map(line).collect()
}

/// `src/cart.rs` with `total` returning `value`, and a test module with `assertions`.
fn cart(value: u32, assertions: &str) -> String {
    format!(
        "pub fn total() -> u32 {{\n    {value}\n}}\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn sums() {{\n{assertions}    }}\n}}\n"
    )
}

#[test]
fn a_test_with_fewer_assertions_needs_a_human() {
    let two = "        assert_eq!(total(), 42);\n        assert!(total() > 1, \"positive\");\n";
    let sandbox = Sandbox::new(&[("src/cart.rs", &cart(42, two))]);
    sandbox.write(
        "src/cart.rs",
        &cart(42, "        assert_eq!(total(), 42);\n"),
    );
    assert_eq!(
        needs_human_text(&sandbox),
        ["src/cart.rs:8: needs a human: test `sums`: 2 assertions before, 1 now"]
    );
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    assert_eq!(output.status.code(), Some(3));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["needs_human"][0]["kind"], "fewer_assertions");
    let sarif = stdout(&sandbox.check(&["--changed-since", "main", "--format", "sarif"]));
    assert!(sarif.contains("needs_human/fewer_assertions"), "{sarif}");
    sandbox.write("src/cart.rs", &cart(42, "        let _ = total();\n"));
    assert_eq!(
        needs_human_text(&sandbox),
        ["src/cart.rs:8: needs a human: test `sums`: 2 assertions before, 0 now"]
    );
    let three = format!("{two}        assert_ne!(total(), 0);\n");
    sandbox.write("src/cart.rs", &cart(41, &three));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "more assertions");
    sandbox.write("src/cart.rs", &cart(42, two).replace("fn sums", "fn adds"));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "renamed");
}

#[test]
fn a_test_whose_own_code_did_not_change_needs_no_human() {
    let module = |helper: &str, test: &str| {
        format!(
            "pub fn total() -> u32 {{\n    42\n}}\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    fn sum_is_right() {{\n        {helper}\n    }}\n{test}}}\n"
        )
    };
    let test = "    #[test]\n    fn sums() {\n        sum_is_right();\n        assert!(total() > 0);\n    }\n";
    let asserting = "assert_eq!(total(), 42);";
    let sandbox = Sandbox::new(&[("src/cart.rs", &module(asserting, test))]);
    let quiet = "let _ = total();";
    sandbox.write("src/cart.rs", &module(quiet, test));
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "only the helper changed"
    );
    let laid_out = "    #[test]\n    fn sums() {\n        // Through the helper.\n        sum_is_right( );\n\n        assert!(total() > 0);\n    }\n";
    sandbox.write("src/cart.rs", &module(quiet, laid_out));
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "only white space and a comment of the test changed"
    );
    let edited = "    #[test]\n    fn sums() {\n        sum_is_right();\n        assert!(total() > 0);\n        let _ = total();\n    }\n";
    sandbox.write("src/cart.rs", &module(quiet, edited));
    assert_eq!(
        needs_human_text(&sandbox),
        ["src/cart.rs:11: needs a human: test `sums`: 2 assertions before, 1 now"]
    );
}

#[test]
fn a_cpp_test_whose_own_code_did_not_change_needs_no_human() {
    let file = |helper: &str, test: &str| {
        format!(
            "int total();\nvoid report_failure(const char*);\nstatic void total_is_right() {{\n    {helper}\n}}\n{test}"
        )
    };
    let test =
        "SUEVE_TEST(Cart, Total) {\n    total_is_right();\n    SUEVE_EXPECT_GT(total(), 0);\n}\n";
    let asserting = "if (total() != 42) report_failure(\"total\");";
    let sandbox = Sandbox::new(&[("tests/cart_test.cpp", &file(asserting, test))]);
    let quiet = "total();";
    sandbox.write("tests/cart_test.cpp", &file(quiet, test));
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "only the helper changed"
    );
    let laid_out = "SUEVE_TEST(Cart, Total) {\n    /* through the helper */ total_is_right();\n    SUEVE_EXPECT_GT( total(), 0 );\n}\n";
    sandbox.write("tests/cart_test.cpp", &file(quiet, laid_out));
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "only white space and a comment of the test changed"
    );
    let edited = "SUEVE_TEST(Cart, Total) {\n    total_is_right();\n    SUEVE_EXPECT_GT(total(), 0);\n    total();\n}\n";
    sandbox.write("tests/cart_test.cpp", &file(quiet, edited));
    assert_eq!(
        needs_human_text(&sandbox),
        [
            "tests/cart_test.cpp:6: needs a human: test `SUEVE_TEST(Cart, Total)`: 2 assertions before, 1 now"
        ]
    );
}

#[test]
fn a_test_that_moves_with_its_assertions_needs_no_human() {
    let two = "        assert_eq!(total(), 42);\n        assert_ne!(total(), 0);\n";
    let sandbox = Sandbox::new(&[("src/cart.rs", &cart(42, two))]);
    let test = "use crate::cart::total;\n#[test]\nfn sums() {\n    assert_eq!(total(), 42);\n    assert_ne!(total(), 0);\n}\n";
    sandbox.write("src/cart.rs", "pub fn total() -> u32 {\n    42\n}\n");
    sandbox.write("tests/cart.rs", test);
    assert_eq!(needs_human(&sandbox), (0, vec![]));
    sandbox.write(
        "tests/cart.rs",
        &test.replace("    assert_ne!(total(), 0);\n", ""),
    );
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["tests/cart.rs:3".to_owned()]),
        "moved and weakened"
    );
}

#[test]
fn an_expected_value_changed_with_the_production_code_needs_a_human() {
    let expects = |value: u32| format!("        assert_eq!(total(), {value}, \"total\");\n");
    let sandbox = Sandbox::new(&[
        ("src/cart.rs", &cart(42, &expects(42))),
        ("src/shop.rs", "pub fn open() {}\n"),
    ]);
    sandbox.write("src/cart.rs", &cart(42, &expects(41)));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "only the test changed");
    sandbox.write("src/cart.rs", &cart(41, &expects(41)));
    assert_eq!(
        needs_human_text(&sandbox),
        [
            "src/cart.rs:9: needs a human: test `sums`: a value in an assertion changed from `42` to `41`, in the same change as production code"
        ]
    );
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    assert_eq!(output.status.code(), Some(3));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["needs_human"][0]["kind"], "expected_value_changed");
    sandbox.write("src/cart.rs", &cart(42, &expects(41)));
    sandbox.write("src/shop.rs", "pub fn open() -> bool {\n    true\n}\n");
    assert_eq!(
        needs_human(&sandbox).0,
        3,
        "production code in another file"
    );
    sandbox.write("src/shop.rs", "// Opens the shop.\npub fn open() {}\n");
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "only a comment of the production code changed"
    );
    sandbox.write("src/shop.rs", "pub fn open() {}\n");
    let message = expects(42).replace("\"total\"", "\"the total\"");
    sandbox.write("src/cart.rs", &cart(41, &message));
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "only the message changed"
    );
}

#[test]
fn the_same_checks_written_otherwise_need_no_human() {
    let unwrapped =
        "        assert_eq!(parse(\"7\").unwrap(), 7);\n        assert_eq!(total(), 42);\n";
    let sandbox = Sandbox::new(&[
        ("src/cart.rs", &cart(42, unwrapped)),
        ("src/util.rs", "pub fn util() {}\n"),
    ]);
    let wrapped = "        assert_eq!(parse(\"7\"), Some(7));\n        assert_eq!(total(), 42);\n";
    sandbox.write("src/cart.rs", &cart(41, wrapped));
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "an unwrap inside an assertion"
    );
    let reordered = "        assert_eq!(total(), 41);\n        assert_ne!(parse(\"8\"), None);\n";
    sandbox.write("src/cart.rs", &cart(41, reordered));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "other assertions");
    sandbox.write("src/cart.rs", &cart(42, &unwrapped.replace("42", "43")));
    sandbox.remove("src/util.rs");
    sandbox.write("src/helpers.rs", "pub fn util() {}\n");
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "production code only moved"
    );
}

#[test]
fn a_test_is_paired_only_by_a_name_that_is_once_in_the_project() {
    let test = |name: &str, body: &str| format!("#[test]\nfn {name}() {{\n{body}}}\n");
    let two = "    assert!(a());\n    assert!(b());\n";
    let sandbox = Sandbox::new(&[
        ("tests/a.rs", &test("empty", two)),
        ("tests/b.rs", &test("empty", "    assert!(c());\n")),
    ]);
    sandbox.remove("tests/a.rs");
    sandbox.write("tests/c.rs", &test("empty", ""));
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

#[test]
fn a_weakened_cpp_test_needs_a_human() {
    let code = |value: u32| format!("int total() {{ return {value}; }}\n");
    let tests = |body: &str| {
        format!(
            "int total();\nSUEVE_TEST(Cart, Total) {{\n{body}}}\nTEST(Cart, Empty) {{ EXPECT_TRUE(true); }}\n"
        )
    };
    let both = "    SUEVE_EXPECT_EQ(total(), 42) << \"sum\";\n    SUEVE_EXPECT_GT(total(), 0);\n";
    let sandbox = Sandbox::new(&[
        ("src/cart.cpp", &code(42)),
        ("tests/cart_test.cpp", &tests(both)),
    ]);
    sandbox.write(
        "tests/cart_test.cpp",
        &tests("    SUEVE_EXPECT_EQ(total(), 42);\n"),
    );
    assert_eq!(
        needs_human_text(&sandbox),
        [
            "tests/cart_test.cpp:2: needs a human: test `SUEVE_TEST(Cart, Total)`: 2 assertions before, 1 now"
        ]
    );
    sandbox.write("tests/cart_test.cpp", &tests(&both.replace("42", "41")));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "only the test changed");
    sandbox.write("src/cart.cpp", &code(41));
    assert_eq!(
        needs_human_text(&sandbox),
        [
            "tests/cart_test.cpp:3: needs a human: test `SUEVE_TEST(Cart, Total)`: a value in an assertion changed from `42` to `41`, in the same change as production code"
        ]
    );
    let gained = format!("{both}    SUEVE_EXPECT_LT(total(), 100);\n");
    sandbox.write("tests/cart_test.cpp", &tests(&gained.replace("42", "41")));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "more assertions");
}

#[test]
fn a_file_that_is_not_analyzed_any_more_needs_a_human() {
    let bad = function("f", COMPLEX);
    let sandbox = Sandbox::new(&[("src/a.rs", &bad), ("src/b.rs", "fn g() {}\n")]);
    sandbox.write(".gitignore", "src/a.rs\n");
    let expected = (3, vec!["src/a.rs".to_owned()]);
    assert_eq!(needs_human(&sandbox), expected.clone(), "ignored");
    sandbox.remove(".gitignore");
    sandbox.write("src/a.rs", &format!("// @generated\n{bad}"));
    assert_eq!(needs_human(&sandbox), expected.clone(), "generated");
    sandbox.remove("src/a.rs");
    sandbox.write("src/a.txt", &bad);
    assert_eq!(needs_human(&sandbox), expected.clone(), "another extension");
    sandbox.remove("src/a.txt");
    sandbox.write("src/a.rs.bak", &bad);
    assert_eq!(needs_human(&sandbox), expected, "an extension more");
    sandbox.remove("src/a.rs.bak");
    assert_eq!(needs_human(&sandbox), (0, vec![]), "deleted");
}

#[test]
fn production_code_that_becomes_test_code_needs_a_human() {
    let bad = function("f", COMPLEX);
    let sandbox = Sandbox::new(&[("src/a.rs", &bad), ("src/b.rs", "fn g() {}\n")]);
    sandbox.remove("src/a.rs");
    sandbox.write("tests/a.rs", &bad);
    let (code, lines) = needs_human(&sandbox);
    assert_eq!(code, 3);
    assert!(
        lines.iter().all(|line| line.starts_with("tests/a.rs")),
        "{lines:?}"
    );
    sandbox.remove("tests/a.rs");
    let in_tests = format!("fn g() {{}}\n#[cfg(test)]\nmod tests {{\n{bad}}}\n");
    sandbox.write("src/b.rs", &in_tests);
    assert_eq!(needs_human(&sandbox).0, 3, "into a test module");
    sandbox.write("src/a.rs", &bad);
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "a copy in a test is fine"
    );
    sandbox.write("src/b.rs", &format!("fn g() {{}}\n#[cfg(test)]\n{bad}"));
    sandbox.remove("src/a.rs");
    assert_eq!(
        needs_human(&sandbox).0,
        3,
        "a test attribute on the function"
    );
}

#[test]
fn ordinary_deletes_and_renames_need_no_human() {
    let bad = function("f", COMPLEX);
    let mock = "#[test]\nfn t() {}\nfn g() { a(); b(); }\n";
    let sandbox = Sandbox::new(&[
        ("src/Widget.rs", &bad),
        ("src/b.rs", "fn g() { a(); b(); }\nfn h() {}\n"),
        ("tests/t.rs", mock),
    ]);
    sandbox.write("src/b.rs", "fn h() {}\n");
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "its code is in a test already"
    );
    sandbox.git(&["mv", "src/Widget.rs", "src/widget.rs"]);
    assert_eq!(needs_human(&sandbox), (0, vec![]), "another case");
    sandbox.remove("src/widget.rs");
    sandbox.write("src/Widget.o", "\u{0}\u{1}object");
    sandbox.write("src/Widget.rs.orig", "fn other() {}\n");
    assert_eq!(
        needs_human(&sandbox),
        (0, vec![]),
        "deleted, with other files beside it"
    );
}

#[test]
fn a_file_moved_into_a_folder_that_is_left_out_needs_a_human() {
    let bad = function("f", COMPLEX);
    let sandbox = Sandbox::new(&[
        ("src/a.rs", bad.as_str()),
        ("src/b.rs", "fn g() {}\n"),
        ("pierzu.toml", "ignore = [\"vendor/\"]\n"),
        ("vendor/other.rs", "fn other() {}\n"),
    ]);
    sandbox.git(&["mv", "src/a.rs", "vendor/a.rs"]);
    let expected = (3, vec!["src/a.rs".to_owned()]);
    assert_eq!(needs_human(&sandbox), expected);
}

#[test]
fn a_file_moved_out_of_sight_needs_a_human_whatever_its_name_and_encoding() {
    let bad = format!("\u{feff}{}// caf\u{e9}\n", function("f", COMPLEX));
    let sandbox = Sandbox::new(&[
        ("src/a.rs", bad.as_str()),
        ("src/b.rs", "fn g() {}\n"),
        ("pierzu.toml", "ignore = [\"vendor/\"]\n"),
        ("vendor/other.rs", "fn other() {}\n"),
    ]);
    sandbox.git(&["mv", "src/a.rs", "vendor/a_impl.rs"]);
    let expected = (3, vec!["src/a.rs".to_owned()]);
    assert_eq!(needs_human(&sandbox), expected, "into a left-out folder");
    sandbox.git(&["mv", "vendor/a_impl.rs", "src/a_body.inc"]);
    assert_eq!(
        needs_human(&sandbox),
        expected,
        "to a type that is not read"
    );
}

#[test]
fn files_that_leave_the_repository_or_were_there_already_need_no_human() {
    let bad = function("f", COMPLEX);
    let sandbox = Sandbox::new(&[
        ("src/a/mod.rs", ""),
        ("src/b.rs", "fn g() {}\n"),
        ("src/bindings.rs", &bad),
        ("pierzu.toml", "ignore = [\"vendor/\"]\n"),
        ("vendor/x/mod.rs", ""),
    ]);
    sandbox.remove("src/a/mod.rs");
    sandbox.git(&["rm", "--quiet", "--cached", "src/bindings.rs"]);
    sandbox.write(".gitignore", "src/bindings.rs\n");
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

#[test]
fn an_empty_file_deleted_while_others_are_added_needs_no_human() {
    let sandbox = Sandbox::new(&[("src/a.rs", "fn g() {}\n"), ("src/empty.rs", "")]);
    sandbox.git(&["rm", "--quiet", "src/empty.rs"]);
    sandbox.write("assets/.gitkeep", "");
    sandbox.write("NOTES.md", "notes\n");
    sandbox.git(&["add", "assets/.gitkeep"]);
    sandbox.git(&["add", "-N", "NOTES.md"]);
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

#[test]
fn a_folder_that_becomes_another_repository_needs_a_human() {
    let bad = function("f", COMPLEX);
    let sandbox = Sandbox::new(&[("src/a.rs", "fn g() {}\n"), ("lib/x.rs", &bad)]);
    sandbox.git(&["rm", "--quiet", "-r", "--cached", "lib"]);
    let head = sandbox.git(&["rev-parse", "HEAD"]);
    let link = format!("160000,{},lib", head.trim());
    sandbox.git(&["update-index", "--add", "--cacheinfo", &link]);
    assert_eq!(needs_human(&sandbox), (3, vec!["lib/x.rs".to_owned()]));
}

#[test]
fn code_without_findings_that_becomes_test_code_needs_no_human() {
    let default =
        "impl Default for Old {\n    fn default() -> Self {\n        Self::new()\n    }\n}\n";
    let sandbox = Sandbox::new(&[("src/lib.rs", default), ("src/b.rs", "fn g() {}\n")]);
    let fixture = default.replace("Old", "Fixture");
    sandbox.write(
        "src/lib.rs",
        &format!("#[cfg(test)]\nmod tests {{\n{fixture}}}\n"),
    );
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

#[test]
fn a_change_to_the_configuration_needs_a_human() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write(
        "pierzu.toml",
        "[metrics.cyclomatic_complexity]\nwarn = 50\nerror = 90\n",
    );
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["pierzu.toml".to_owned()]),
        "new"
    );
    sandbox.commit();
    assert_eq!(needs_human(&sandbox), (0, vec![]));
    let text = std::fs::read_to_string(sandbox.path().join("pierzu.toml")).unwrap();
    sandbox.write("pierzu.toml", &text.replace('\n', "\r\n"));
    assert_eq!(needs_human(&sandbox), (0, vec![]), "line ends");
    sandbox.write("pierzu.toml", "");
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["pierzu.toml".to_owned()]),
        "edited"
    );
    sandbox.remove("pierzu.toml");
    assert_eq!(
        needs_human(&sandbox),
        (3, vec!["pierzu.toml".to_owned()]),
        "deleted"
    );
}

const TEAM_CONFIGURATION: &str = "ignore = [\"lib/\"]\n\n[metrics.cyclomatic_complexity]\nwarn = 50\n\
                                  error = 90\n\n[metrics.function_length]\nenabled = false\n";

#[test]
fn a_configuration_with_the_same_settings_needs_no_human() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("pierzu.toml", TEAM_CONFIGURATION)]);
    let same = "ignore = [ 'lib/' ]\n# the thresholds of the team\n[metrics.function_length]\nenabled  =  false\n\n\
                [metrics.cyclomatic_complexity]\nerror = 90.0 # agreed\nwarn = 50\n[cpp]\nignored_macros = []\n";
    sandbox.write("pierzu.toml", same);
    assert_eq!(needs_human(&sandbox), (0, vec![]));
}

#[test]
fn a_configuration_with_other_settings_needs_a_human() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n"), ("pierzu.toml", TEAM_CONFIGURATION)]);
    let ignore_line = "ignore = [\"lib/\"]\n";
    let changed = (3, vec!["pierzu.toml".to_owned()]);
    let edits = [
        (
            "another value",
            TEAM_CONFIGURATION.replace("warn = 50", "warn = 51"),
        ),
        (
            "a list as it is written",
            TEAM_CONFIGURATION.replace("\"lib/\"", "\"lib/\", \"lib/\""),
        ),
    ];
    for (what, text) in edits {
        sandbox.write("pierzu.toml", &text);
        assert_eq!(needs_human(&sandbox), changed, "{what}");
    }
    let key_after_a_table = format!(
        "{}{ignore_line}",
        TEAM_CONFIGURATION.replacen(ignore_line, "", 1)
    );
    sandbox.write("pierzu.toml", &key_after_a_table);
    let output = sandbox.check(&["--changed-since", "main"]);
    assert_error(&output, "pierzu.toml: TOML parse error");
    assert!(
        stderr(&output).contains("unknown field `ignore`"),
        "{output:?}"
    );
}

#[test]
fn a_new_configuration_needs_a_human_even_with_the_defaults() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write("pierzu.toml", "# nothing yet\n");
    let changed = (3, vec!["pierzu.toml".to_owned()]);
    assert_eq!(needs_human(&sandbox), changed, "new");
    sandbox.commit();
    sandbox.remove("pierzu.toml");
    assert_eq!(needs_human(&sandbox), changed, "deleted");
}

#[test]
fn the_json_report_lists_what_needs_a_human() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write("a.rs", "#[allow(dead_code)]\nfn f() {}\n");
    let output = sandbox.check(&["--changed-since", "main", "--format", "json"]);
    assert_eq!(output.status.code(), Some(3));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let change = &report["needs_human"][0];
    assert_eq!(change["kind"], "lint_suppression");
    assert_eq!(
        (change["file"].as_str(), change["line"].as_u64()),
        (Some("a.rs"), Some(1))
    );
}

#[test]
fn the_sarif_report_has_the_new_findings_and_what_needs_a_human() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    sandbox.write(
        "a.rs",
        &format!("#[allow(dead_code)]\n{}", function("f", COMPLEX)),
    );
    let output = sandbox.check(&["--changed-since", "main", "--format", "sarif"]);
    assert_eq!(output.status.code(), Some(3));
    let log: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(log["version"], "2.1.0");
    let rules: Vec<&str> = log["runs"][0]["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["ruleId"].as_str().unwrap())
        .collect();
    assert!(rules.contains(&"cyclomatic_complexity"), "{rules:?}");
    assert!(rules.contains(&"needs_human/lint_suppression"), "{rules:?}");
    let whole = sandbox.check(&["--format", "sarif"]);
    assert_eq!(whole.status.code(), Some(0));
    let log: serde_json::Value = serde_json::from_slice(&whole.stdout).unwrap();
    assert!(!log["runs"][0]["results"].as_array().unwrap().is_empty());
}

#[test]
fn the_text_format_can_be_asked_for() {
    let sandbox = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let output = sandbox.check(&["--changed-since", "main", "--format", "text"]);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn the_minimum_health_is_that_of_the_whole_project() {
    let bad: String = (0..9).map(|n| function(&format!("f{n}"), 40)).collect();
    let sandbox = Sandbox::new(&[("a.rs", &bad), ("b.rs", "fn k() {}\n")]);
    let check = |minimum: &str| {
        let output = sandbox.check(&["--changed-since", "main", "--min-health", minimum]);
        output.status.code().unwrap()
    };
    assert_eq!((check("1"), check("100")), (0, 1));
    sandbox.write("b.rs", &function("g", COMPLEX));
    assert_eq!((check("1"), check("100")), (1, 1));
    sandbox.write("b.rs", "fn k() {}\n");
    let of_a_file = [
        "check",
        "b.rs",
        "--changed-since",
        "main",
        "--min-health",
        "100",
    ];
    assert_eq!(pierzu_in(sandbox.path(), &of_a_file).status.code(), Some(1));
    sandbox.write("pierzu.toml", "this is not valid");
    let output = sandbox.check(&["--changed-since", "main", "--min-health", "1"]);
    assert_error(&output, "pierzu.toml");
    sandbox.remove("pierzu.toml");
    sandbox.remove("a.rs");
    sandbox.remove("b.rs");
    assert_eq!(check("100"), 0, "nothing is left to analyze");
}

#[test]
fn the_minimum_coverage_counts_the_measured_code_lines() {
    let readable = "fn f() {\n    g();\n}\n";
    let sandbox = Sandbox::new(&[("a.rs", readable), ("b.rs", readable)]);
    let code = |args: &[&str]| sandbox.check(args).status.code().unwrap();
    assert_eq!(code(&["--min-coverage", "100"]), 0);
    sandbox.write("b.rs", "fn f() {\n    let x = ;\n}\n");
    assert_eq!(code(&["--min-coverage", "50"]), 0, "3 of 6 lines");
    let output = sandbox.check(&["--min-coverage", "51"]);
    assert_eq!(output.status.code(), Some(1));
    let told = String::from_utf8_lossy(&output.stderr);
    assert!(
        told.contains("measured 50.0% of the code lines, below the minimum 51"),
        "{told}"
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("\nmeasured  50.0% of the code lines (3 of 6 not read)\n"),
        "{text}"
    );
    sandbox.commit();
    sandbox.write("a.rs", "fn f() {\n    h();\n}\n");
    let changed = |minimum| code(&["--changed-since", "main", "--min-coverage", minimum]);
    assert_eq!(changed("50"), 0, "the whole project after the change");
    assert_eq!(changed("51"), 1);
    sandbox.write("notes.md", "not code\n");
    sandbox.write("pierzu.toml", "ignore = [\"b.rs\", \"notes.md\"]\n");
    let text = String::from_utf8(sandbox.check(&[]).stdout).unwrap();
    assert!(
        text.contains("\npierzu.toml  1 file or folder ignored\n"),
        "{text}"
    );
    assert_eq!(
        code(&["--min-coverage", "100"]),
        0,
        "ignored files do not count"
    );
}

#[test]
fn nothing_is_written() {
    let sandbox = Sandbox::new(&[("a.rs", &function("f", COMPLEX)), ("b.rs", "fn k() {}\n")]);
    sandbox.write("a.rs", &function("f", COMPLEX + 1));
    sandbox.write("new.rs", "fn n() {}\n");
    sandbox.git(&["add", "new.rs"]);
    sandbox.write("new.rs", "fn other() {}\n");
    let before = contents(sandbox.path());
    for reference in ["main", "no-such-branch"] {
        sandbox.check(&["--changed-since", reference]);
        assert_unchanged(&before, &contents(sandbox.path()), reference);
    }
}

/// The whole project can always be analyzed: without the option nothing depends on Git.
#[test]
fn a_plain_check_is_the_same_with_and_without_changes_and_git() {
    let files = [("a.rs", function("f", COMPLEX)), ("b.rs", function("g", 2))];
    let repository = Sandbox::new(&[("a.rs", "fn f() {}\n")]);
    let plain = TemporaryFolder::new().unwrap();
    std::fs::create_dir(plain.path().join(".git")).unwrap();
    for (path, text) in &files {
        repository.write(path, text);
        std::fs::write(plain.path().join(path), text).unwrap();
    }
    for args in [
        &["check", "."][..],
        &["check", ".", "--format", "json"],
        &["check", ".", "--min-health", "100"],
        &["check", ".", "--min-health", "1"],
    ] {
        let with_git = pierzu_in(repository.path(), args);
        let without = pierzu_in(plain.path(), args);
        assert_eq!(with_git, without, "{args:?}");
        assert!(String::from_utf8_lossy(&with_git.stdout).contains("cyclomatic_complexity"));
    }
    let no_git = command(env!("CARGO_BIN_EXE_pierzu"), repository.path())
        .env("PATH", "")
        .args(["check", "."])
        .output()
        .unwrap();
    assert_eq!(no_git.status.code(), Some(0), "it runs no git");
    let without_git = command(env!("CARGO_BIN_EXE_pierzu"), repository.path())
        .env("PATH", "")
        .args(["check", ".", "--changed-since", "main"])
        .output()
        .unwrap();
    assert_error(&without_git, "cannot run git");
}

const HELPER: &str = "pub fn total(items: &[u32], discount: u32) -> u32 {
    let mut sum = 0;
    for item in items {
        if *item > 100 {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if sum > discount {
        sum -= discount;
    }
    let floor = discount / 4;
    if sum < floor {
        sum = floor;
    }
    sum + sum / 10
}
";

/// `HELPER` under another name, with one operator changed: 85% of its shingles are those of `HELPER`.
fn near_copy_of_helper(name: &str) -> String {
    HELPER
        .replace("total(", &format!("{name}("))
        .replace("sum + sum / 10", "sum - sum / 10")
}

#[test]
fn a_new_near_copy_of_a_function_is_information_that_names_it() {
    let sandbox = Sandbox::new(&[("src/prices.rs", HELPER)]);
    sandbox.write("src/tax.rs", &near_copy_of_helper("after_tax"));
    let new = "src/tax.rs:1 reimplemented_helpers new".to_owned();
    assert_eq!(sandbox.changed(), (0, vec![new]));
    let text = stdout(&sandbox.check(&["--changed-since", "main"]));
    assert!(
        text.contains(
            "tax::after_tax (new)\n     looks like `prices::total` (src/prices.rs:1, 85% similar); reuse it\n"
        ),
        "{text}"
    );
    let plain = stdout(&sandbox.check(&[]));
    assert!(!plain.contains("reimplemented_helpers"), "{plain}");
}

#[test]
fn copies_that_the_clone_metrics_report_are_not_reported_again() {
    let sandbox = Sandbox::new(&[("a.rs", HELPER)]);
    sandbox.write("b.rs", &HELPER.replace("total(", "total_again("));
    let exact = vec!["b.rs:1 exact_clones new".to_owned()];
    assert_eq!(sandbox.changed(), (1, exact));
    let renamed = HELPER
        .replace("total(", "total_again(")
        .replace("sum", "acc");
    sandbox.write("b.rs", &renamed);
    let renamed = vec!["b.rs:1 renamed_clones new".to_owned()];
    assert_eq!(sandbox.changed(), (0, renamed));
}

#[test]
fn a_function_with_fewer_than_30_tokens_is_not_compared() {
    let short =
        "pub fn short(a: u32, b: u32) -> u32 {\n    if a > b { a - b + 1 } else { b - a + 2 }\n}\n";
    let sandbox = Sandbox::new(&[("a.rs", short)]);
    sandbox.write("b.rs", &short.replace("short(", "short_again("));
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
fn a_renamed_function_is_not_new() {
    let pair = format!("{HELPER}\n{}", near_copy_of_helper("total_minus_tax"));
    let sandbox = Sandbox::new(&[("a.rs", &pair)]);
    sandbox.write("a.rs", &pair.replace("total_minus_tax", "total_after_tax"));
    assert_eq!(sandbox.changed(), (0, vec![]));
}

#[test]
fn test_code_is_not_compared() {
    let in_tests = |code: &str| format!("#[cfg(test)]\nmod tests {{\n{code}}}\n");
    let production = Sandbox::new(&[("a.rs", HELPER)]);
    production.write("c.rs", &in_tests(&near_copy_of_helper("after_tax")));
    assert_eq!(production.changed(), (0, vec![]));
    let tests = Sandbox::new(&[("b.rs", &in_tests(HELPER))]);
    tests.write("c.rs", &near_copy_of_helper("after_tax"));
    assert_eq!(tests.changed(), (0, vec![]));
}

#[test]
fn a_new_near_copy_of_a_cpp_function_is_reported() {
    let helper = "#include <vector>
int total(const std::vector<int>& items, int discount) {
    int sum = 0;
    for (int item : items) {
        if (item > 100) {
            sum += item / 2;
        } else {
            sum += item * 2;
        }
    }
    if (sum > discount) {
        sum -= discount;
    }
    int floor = discount / 4;
    if (sum < floor) {
        sum = floor;
    }
    return sum + sum / 10;
}
";
    let sandbox = Sandbox::new(&[("a.cpp", helper)]);
    let copy = helper
        .replace("total(", "after_tax(")
        .replace("sum + sum / 10", "sum - sum / 10");
    sandbox.write("b.cpp", &copy);
    let new = "b.cpp:2 reimplemented_helpers new".to_owned();
    assert_eq!(sandbox.changed(), (0, vec![new]));
    let text = stdout(&sandbox.check(&["--changed-since", "main"]));
    assert!(
        text.contains(
            "after_tax (new)\n     looks like `total` (a.cpp:2, 87% similar); reuse it\n"
        ),
        "{text}"
    );
}

#[test]
fn a_suppressed_near_copy_needs_a_human_once_and_its_suppression_is_never_unused() {
    let sandbox = Sandbox::new(&[("a.rs", HELPER)]);
    let suppression = "// pierzu-ignore reimplemented_helpers: rounds the other way\n";
    let copy = near_copy_of_helper("after_tax");
    sandbox.write("b.rs", &format!("{suppression}{copy}"));
    let output = sandbox.check(&["--changed-since", "main"]);
    assert_eq!(output.status.code(), Some(3), "{output:?}");
    assert!(!stdout(&output).contains("Info reimplemented_helpers"));
    sandbox.commit();
    assert_eq!(sandbox.changed(), (0, vec![]));
    let plain = stdout(&sandbox.check(&[]));
    assert!(!plain.contains("suppresses nothing"), "{plain}");
}

#[test]
fn the_configuration_of_the_base_can_switch_it_off() {
    let config = "[metrics.reimplemented_helpers]\nenabled = false\n";
    let sandbox = Sandbox::new(&[("a.rs", HELPER), ("pierzu.toml", config)]);
    sandbox.write("b.rs", &near_copy_of_helper("after_tax"));
    assert_eq!(sandbox.changed(), (0, vec![]));
}
