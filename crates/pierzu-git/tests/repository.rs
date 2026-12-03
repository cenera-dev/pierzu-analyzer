// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_git::{Commit, GitError, Repository, TemporaryFolder};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BODY: &str = "fn one() {}\nfn two() {}\nfn three() {}\nfn four() {}\n";

struct Sandbox {
    path: PathBuf,
    _folder: Option<TemporaryFolder>,
}

impl Sandbox {
    fn empty() -> Self {
        let folder = TemporaryFolder::new().unwrap();
        let sandbox = Self::in_folder(folder.path().to_path_buf());
        Self {
            _folder: Some(folder),
            ..sandbox
        }
    }

    fn in_folder(path: PathBuf) -> Self {
        std::fs::create_dir_all(&path).unwrap();
        let sandbox = Self {
            path,
            _folder: None,
        };
        sandbox.git(&["init", "--quiet", "--initial-branch=main"]);
        let config = "[user]\n\tname = Test\n\temail = test@example.com\n\
                      [core]\n\tautocrlf = false\n[commit]\n\tgpgsign = false\n\
                      [maintenance]\n\tauto = false\n[gc]\n\tauto = 0\n";
        let file = sandbox.path.join(".git/config");
        let mut file = OpenOptions::new().append(true).open(file).unwrap();
        file.write_all(config.as_bytes()).unwrap();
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
        &self.path
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.path().join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        git(self.path(), args)
    }

    fn commit(&self) {
        self.git(&["add", "--all"]);
        self.commit_index();
    }

    fn commit_index(&self) {
        self.git(&["commit", "--quiet", "--allow-empty", "-m", "change"]);
    }

    fn add_entry(&self, mode: &str, content: &str, path: &str) {
        let blob = self.git(&["hash-object", "-w", content]);
        let entry = format!("{mode},{blob},{path}");
        self.git(&["update-index", "--add", "--cacheinfo", &entry]);
    }

    fn repository(&self) -> Repository {
        Repository::open(self.path()).unwrap()
    }

    fn head(&self) -> Commit {
        self.repository().merge_base("HEAD").unwrap()
    }
}

/// Tests can run in a hook, whose variables point Git at the repository of the developer.
fn git_command(folder: &Path) -> Command {
    let mut command = Command::new("git");
    for (variable, _) in std::env::vars_os() {
        if variable.to_string_lossy().starts_with("GIT_") {
            command.env_remove(variable);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .args(["-c", "protocol.file.allow=always"])
        .current_dir(folder);
    command
}

fn git(folder: &Path, args: &[&str]) -> String {
    text(args, git_command(folder).args(args).output().unwrap())
}

fn text(args: &[&str], output: Output) -> String {
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn git_with_input(folder: &Path, args: &[&str], input: &str) -> String {
    let mut child = git_command(folder)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    text(args, child.wait_with_output().unwrap())
}

/// Every file below `folder` with its bytes.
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

fn exported(sandbox: &Sandbox) -> Vec<String> {
    let export = sandbox
        .repository()
        .export(&sandbox.head(), |_| true)
        .unwrap();
    contents(export.path())
        .into_keys()
        .map(|path| {
            let relative = path.strip_prefix(export.path()).unwrap();
            relative.to_str().unwrap().replace('\\', "/")
        })
        .collect()
}

#[test]
fn an_export_has_the_wanted_files_of_the_commit_and_is_deleted() {
    let sandbox = Sandbox::new(&[("src/a b.rs", "old"), ("src/ñ.rs", "n"), ("big.bin", "x")]);
    sandbox.write("src/a b.rs", "new");
    let export = sandbox
        .repository()
        .export(&sandbox.head(), |path| path.ends_with(".rs"))
        .unwrap();
    let path = export.path().to_path_buf();
    let read = |name: &str| std::fs::read_to_string(path.join(name));
    assert_eq!(read("src/a b.rs").unwrap(), "old");
    assert_eq!(read("src/ñ.rs").unwrap(), "n");
    assert!(read("big.bin").is_err());
    assert!(path.join(".git").is_dir());
    drop(export);
    assert!(!path.exists());
}

#[test]
fn an_export_has_the_bytes_that_git_stores() {
    let attributes = "*.rs text eol=crlf ident filter=test working-tree-encoding=UTF-16\n";
    let text = "// $Id$\na\n\nb";
    let crlf = "a\r\nb\r\n";
    let sandbox = Sandbox::new(&[("a.rs", text), ("empty.rs", ""), ("crlf.rs", crlf)]);
    sandbox.git(&["config", "core.autocrlf", "true"]);
    sandbox.git(&["config", "filter.test.smudge", "echo filtered"]);
    sandbox.write(".gitattributes", attributes);
    let export = sandbox
        .repository()
        .export(&sandbox.head(), |_| true)
        .unwrap();
    for (name, expected) in [("a.rs", text), ("empty.rs", ""), ("crlf.rs", crlf)] {
        let stored = std::fs::read_to_string(export.path().join(name)).unwrap();
        assert_eq!(stored, expected);
    }
}

/// Unchanged files are taken from the working tree; whatever the working tree has, the export has what `cat-file` reads.
#[test]
fn an_export_has_the_bytes_of_cat_file_whatever_the_working_tree_has() {
    let mut files: Vec<(String, String)> = (0..60)
        .map(|number| {
            (
                format!("src/m{}/f{number}.rs", number % 4),
                BODY.repeat(number % 3),
            )
        })
        .collect();
    files.push(("lf.rs".to_owned(), "a\nb\n".to_owned()));
    files.push(("crlf.rs".to_owned(), "a\r\nb\r\n".to_owned()));
    files.push(("mixed.rs".to_owned(), "a\r\nb\n".to_owned()));
    files.push(("gone.rs".to_owned(), "gone".to_owned()));
    files.push(("now_a_folder.rs".to_owned(), "x".to_owned()));
    let as_pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let sandbox = Sandbox::new(&as_pairs);
    sandbox.write("src/m1/f1.rs", "changed");
    sandbox.write("lf.rs", "a\r\nb\r\n");
    sandbox.write("crlf.rs", "a\nb\n");
    sandbox.write("mixed.rs", "a\r\nb\r\n");
    std::fs::remove_file(sandbox.path().join("gone.rs")).unwrap();
    std::fs::remove_file(sandbox.path().join("now_a_folder.rs")).unwrap();
    sandbox.write("now_a_folder.rs/inside.rs", "x");
    let export = sandbox
        .repository()
        .export(&sandbox.head(), |_| true)
        .unwrap();
    let found = contents(export.path());
    assert_eq!(found.len(), files.len());
    for (path, _) in &files {
        let stored = git_command(sandbox.path())
            .args(["cat-file", "blob", &format!("HEAD:{path}")])
            .output()
            .unwrap()
            .stdout;
        assert_eq!(found[&export.path().join(path)], stored, "{path}");
    }
}

#[test]
fn replaced_objects_and_grafts_do_not_change_the_base() {
    let sandbox = Sandbox::new(&[("a.rs", "real")]);
    let first = sandbox.git(&["rev-parse", "HEAD"]);
    sandbox.commit();
    let base = sandbox.git(&["rev-parse", "HEAD"]);
    sandbox.git(&["checkout", "--quiet", "-b", "feature"]);
    sandbox.commit();
    let head = sandbox.git(&["rev-parse", "HEAD"]);
    sandbox.write(".git/info/grafts", &format!("{head} {first}\n"));
    let moved = sandbox.git(&["merge-base", "main", "HEAD"]);
    assert_eq!(moved, first, "a graft has an effect without the guard");

    sandbox.write("fake", "fake");
    let fake = sandbox.git(&["hash-object", "-w", "fake"]);
    let real = sandbox.git(&["rev-parse", "HEAD:a.rs"]);
    sandbox.git(&["replace", &real, &fake]);
    let repository = sandbox.repository();
    let commit = repository.merge_base("main").unwrap();
    assert_eq!(commit.id(), base);
    let export = repository.export(&commit, |_| true).unwrap();
    let text = std::fs::read_to_string(export.path().join("a.rs")).unwrap();
    assert_eq!(text, "real");
}

#[test]
fn nothing_takes_the_place_of_a_reference() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let base = sandbox.git(&["rev-parse", "HEAD"]);
    let full = "refs/remotes/origin/main";
    sandbox.git(&["update-ref", full, &base]);
    sandbox.git(&["symbolic-ref", "refs/remotes/origin/HEAD", full]);
    // A name that is not UTF-8, below a name that is asked for.
    let mut packed = std::fs::read(sandbox.path().join(".git/packed-refs")).unwrap_or_default();
    packed.extend(format!("{base} refs/heads/remote/ni").bytes());
    packed.extend(b"\xf1o\n");
    std::fs::write(sandbox.path().join(".git/packed-refs"), packed).unwrap();
    sandbox.git(&["tag", "v1"]);
    sandbox.git(&["tag", "-a", "v2", "-m", "v2"]);
    sandbox.git(&["checkout", "--quiet", "-b", "feature"]);
    sandbox.commit();
    let head = sandbox.git(&["rev-parse", "HEAD"]);
    let repository = sandbox.repository();
    let gives = |name: &str, id: &str| {
        assert_eq!(repository.merge_base(name).unwrap().id(), id, "{name}");
    };
    let upper = base.to_uppercase();
    let names = ["origin/main", "v1", "v2", "tags/v1", "heads/main", "main"];
    for name in names
        .into_iter()
        .chain(["feature~1", "HEAD^", full, &base, &upper])
    {
        gives(name, &base);
    }
    let first = sandbox.git(&["rev-parse", "v2"]);
    gives(&first, &base);

    sandbox.write(".git/origin/main", &head);
    let taken = sandbox.git(&["rev-parse", "origin/main"]);
    assert_eq!(taken, head, "a file has an effect without the guard");
    gives("origin/main", &base);

    sandbox.git(&["pack-refs", "--all"]);
    sandbox.git(&["update-ref", "refs/heads/Main", "HEAD"]);
    sandbox.git(&["update-ref", "refs/remotes/origin/Main", "HEAD"]);
    for name in ["main", "refs/heads/main", "origin/main", full] {
        gives(name, &base);
    }
    gives("Main", &head);
    for symbolic in [
        "origin",
        "origin/HEAD",
        "refs/remotes/origin/HEAD",
        "remote",
    ] {
        let error = repository.merge_base(symbolic).unwrap_err();
        assert!(matches!(error, GitError::UnknownCommit(_)), "{error}");
    }

    let no_commit = "1".repeat(64);
    sandbox.write(&format!(".git/{no_commit}"), &head);
    assert!(repository.merge_base(&no_commit).is_err());

    sandbox.git(&["tag", "origin/main", "HEAD"]);
    sandbox.git(&["tag", "origin/HEAD", "HEAD"]);
    for name in ["origin/main", "origin/main~0", "origin/HEAD"] {
        let error = repository.merge_base(name).unwrap_err();
        assert!(matches!(error, GitError::Ambiguous(_)), "{error}");
    }
    gives(full, &base);
}

#[test]
fn a_repository_whose_files_are_elsewhere_is_the_one_that_is_read() {
    let outer = Sandbox::new(&[("outer.rs", "a")]);
    let inner = Sandbox::in_folder(outer.path().join("inner"));
    inner.write("inner.rs", "a");
    inner.commit();
    let head = inner.git(&["rev-parse", "HEAD"]);
    inner.git(&["config", "core.worktree", "../.."]);
    let repository = Repository::open(&outer.path().join("inner")).unwrap();
    let commit = repository.merge_base("HEAD").unwrap();
    assert_eq!(commit.id(), head);
    let export = repository.export(&commit, |_| true).unwrap();
    assert!(export.path().join("inner.rs").exists());
}

#[test]
fn white_space_at_the_end_of_a_folder_is_part_of_its_name() {
    let parent = TemporaryFolder::new().unwrap();
    // Windows removes a plain space.
    let space = if cfg!(windows) { "\u{3000}" } else { " " };
    let name = format!("project{space}");
    for (name, file) in [("project", "wrong.rs"), (&name, "right.rs")] {
        let sandbox = Sandbox::in_folder(parent.path().join(name));
        sandbox.write(file, "a");
        sandbox.commit();
    }
    let repository = Repository::open(&parent.path().join(&name)).unwrap();
    assert!(repository.root().ends_with(&name));
    let head = repository.merge_base("HEAD").unwrap();
    let export = repository.export(&head, |_| true).unwrap();
    assert!(export.path().join("right.rs").exists());
}

#[test]
fn nothing_is_written_in_the_repository() {
    let sandbox = Sandbox::new(&[("a.rs", BODY), ("b.rs", "b")]);
    sandbox.write("a.rs", "changed");
    sandbox.write("new.rs", "new");
    sandbox.git(&["add", "new.rs"]);
    sandbox.write("new.rs", "newer");
    sandbox.add_entry("100644", "a.rs", "src/one.rs");
    sandbox.commit_index();
    sandbox.git(&["update-index", "--split-index"]);
    let missing = sandbox.git(&["rev-parse", "HEAD:src/one.rs"]);
    let (start, end) = missing.split_at(2);
    let object = sandbox.path().join(".git/objects").join(start).join(end);
    let before_removal = contents(sandbox.path());
    assert!(
        before_removal
            .keys()
            .any(|path| path.to_string_lossy().contains("sharedindex"))
    );
    let repository = sandbox.repository();
    let head = repository.merge_base("main").unwrap();
    drop(repository.export(&head, |_| true).unwrap());
    repository.index().unwrap();
    assert!(contents(sandbox.path()) == before_removal);

    std::fs::rename(&object, sandbox.path().join("object")).unwrap();
    let before = contents(sandbox.path());
    assert!(repository.export(&head, |_| true).is_err());
    assert!(repository.merge_base("no-such-branch").is_err());
    assert!(contents(sandbox.path()) == before);
}

#[test]
fn the_base_is_the_last_common_commit() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let common = sandbox.git(&["rev-parse", "HEAD"]);
    sandbox.git(&["checkout", "--quiet", "-b", "feature"]);
    sandbox.write("b.rs", "b");
    sandbox.commit();
    sandbox.git(&["checkout", "--quiet", "main"]);
    sandbox.write("c.rs", "c");
    sandbox.commit();
    sandbox.git(&["checkout", "--quiet", "--detach", "feature"]);
    let base = sandbox.repository().merge_base("main").unwrap();
    assert_eq!(base.id(), common);
}

#[test]
fn what_cannot_be_compared_is_an_error() {
    let outside = TemporaryFolder::new().unwrap();
    std::fs::write(outside.path().join(".git"), "gitdir: nowhere").unwrap();
    let error = Repository::open(outside.path()).unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("not a git repository")
            || message.contains("does not point to a valid repository"),
        "{message}"
    );

    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let id = sandbox.git(&["rev-parse", "HEAD"]);
    let tree = sandbox.git(&["rev-parse", "HEAD^{tree}"]);
    sandbox.write("a.rs", "stashed");
    sandbox.git(&["stash", "--quiet"]);
    let repository = sandbox.repository();
    for unknown in [
        id.get(..10).unwrap(),
        &"1".repeat(40),
        &tree,
        "no-such-branch",
        "",
        "--all",
        "HEAD:a.rs",
        "^HEAD",
        "HEAD..HEAD",
        "HEAD@{0}",
        "@",
        "@{-1}",
        "FETCH_HEAD",
        "HEAD~5",
        "heads",
        "refs/heads",
        "stash",
        "refs/stash",
        "*",
    ] {
        let error = repository.merge_base(unknown).unwrap_err();
        assert!(matches!(error, GitError::UnknownCommit(_)), "{error}");
    }
    sandbox.git(&["checkout", "--quiet", "--orphan", "unrelated"]);
    sandbox.write("b.rs", "unrelated");
    sandbox.commit();
    let error = repository.merge_base("main").unwrap_err();
    assert!(matches!(error, GitError::NoMergeBase(_)), "{error}");
}

#[test]
fn merge_conflicts_are_found() {
    let sandbox = Sandbox::new(&[("a.rs", "a\n")]);
    sandbox.git(&["checkout", "--quiet", "-b", "feature"]);
    sandbox.write("a.rs", "b\n");
    sandbox.commit();
    sandbox.git(&["checkout", "--quiet", "main"]);
    sandbox.write("a.rs", "c\n");
    sandbox.commit();
    let merge = git_command(sandbox.path())
        .args(["merge", "--quiet", "feature"])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    assert!(sandbox.repository().index().unwrap().has_conflicts);
    sandbox.git(&["merge", "--abort"]);
    assert!(!sandbox.repository().index().unwrap().has_conflicts);
}

#[test]
fn submodules_are_named_and_not_exported() {
    let library = Sandbox::new(&[("lib.rs", "a")]);
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let url = library.path().to_str().unwrap();
    sandbox.git(&["submodule", "--quiet", "add", url, "deps/library"]);
    let before = sandbox.repository();
    let export = before.export(&sandbox.head(), |_| true).unwrap();
    assert!(export.not_files.submodules.is_empty());
    let now = before.index().unwrap().not_files;
    assert!(now.submodules.contains("deps/library"));
    sandbox.commit();
    let export = sandbox
        .repository()
        .export(&sandbox.head(), |_| true)
        .unwrap();
    assert!(export.not_files.submodules.contains("deps/library"));
    assert!(!export.path().join("deps").exists());
    assert_eq!(exported(&sandbox), [".gitmodules", "a.rs"]);

    let inside = Repository::open(&sandbox.path().join("deps/library")).unwrap();
    let head = inside.merge_base("HEAD").unwrap();
    let export = inside.export(&head, |_| true).unwrap();
    let text = std::fs::read_to_string(export.path().join("lib.rs")).unwrap();
    assert_eq!(text, "a", "a submodule is a repository of its own");
}

#[test]
fn a_worktree_and_a_subfolder_are_read_like_the_repository() {
    let sandbox = Sandbox::new(&[("src/a.rs", "a")]);
    let parent = TemporaryFolder::new().unwrap();
    let worktree = parent.path().join("tree");
    sandbox.git(&["worktree", "add", "--quiet", worktree.to_str().unwrap()]);
    std::fs::write(worktree.join("src/a.rs"), "changed").unwrap();
    let repository = Repository::open(&worktree.join("src")).unwrap();
    let head = repository.merge_base("HEAD").unwrap();
    let export = repository.export(&head, |_| true).unwrap();
    let text = std::fs::read_to_string(export.path().join("src/a.rs")).unwrap();
    assert_eq!(text, "a");
}

#[test]
fn hooks_and_monitors_of_the_repository_do_not_run() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let marker = sandbox.path().join("ran");
    let script = format!("#!/bin/sh\necho ran > '{}'\n", marker.display());
    for hook in ["post-checkout", "post-index-change", "monitor"] {
        let name = format!(".git/hooks/{hook}");
        sandbox.write(&name, &script);
        #[cfg(unix)]
        std::fs::set_permissions(
            sandbox.path().join(name),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .unwrap();
    }
    let triggers: [(&str, &str, &[&str]); 2] = [
        ("core.hooksPath", ".git/hooks", &["add", "a.rs"]),
        (
            "core.fsmonitor",
            ".git/hooks/monitor",
            &["ls-files", "--modified"],
        ),
    ];
    for (setting, value, plain) in triggers {
        sandbox.git(&["config", setting, value]);
        sandbox.write("a.rs", setting);
        sandbox.git(plain);
        assert!(marker.exists(), "{setting} has an effect without the guard");
        std::fs::remove_file(&marker).unwrap();
    }
    sandbox.write("a.rs", "b");
    let repository = sandbox.repository();
    let head = repository.merge_base("HEAD").unwrap();
    repository.export(&head, |_| true).unwrap();
    repository.index().unwrap();
    assert!(!marker.exists());
}

#[test]
fn a_repository_without_commits_has_no_base() {
    let sandbox = Sandbox::empty();
    for reference in ["HEAD", "main", "not a name"] {
        let error = sandbox.repository().merge_base(reference).unwrap_err();
        assert!(
            matches!(error, GitError::NoCommitYet),
            "{reference}: {error}"
        );
    }
}

#[test]
fn links_are_not_exported() {
    let sandbox = Sandbox::new(&[("a.rs", "a"), ("target", "a.rs")]);
    sandbox.add_entry("120000", "target", "link.rs");
    sandbox.commit_index();
    sandbox.add_entry("120000", "target", "new.rs");
    assert_eq!(exported(&sandbox), ["a.rs", "target"]);
    let repository = sandbox.repository();
    let export = repository.export(&sandbox.head(), |_| true).unwrap();
    assert!(export.not_files.links.iter().eq(["link.rs"]));
    let now = repository.index().unwrap().not_files;
    assert!(now.links.iter().eq(["link.rs", "new.rs"]));
}

#[test]
#[cfg(windows)]
fn a_name_that_the_system_does_not_allow_stops_only_an_export_that_wants_it() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    sandbox.git(&["config", "core.protectNTFS", "false"]);
    sandbox.add_entry("100644", "a.rs", "aux.h");
    sandbox.commit_index();
    let head = sandbox.head();
    let repository = sandbox.repository();
    let export = repository
        .export(&head, |path| path.ends_with(".rs"))
        .unwrap();
    assert!(export.path().join("a.rs").exists());
    let error = repository.export(&head, |_| true).unwrap_err();
    assert!(
        matches!(&error, GitError::Path(path) if path == "aux.h"),
        "{error}"
    );
}

#[test]
fn a_tree_that_leaves_its_folder_is_not_exported() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let blob = sandbox.git(&["rev-parse", "HEAD:a.rs"]);
    let tree = sandbox.git(&["rev-parse", "HEAD^{tree}"]);
    let evil = git_with_input(
        sandbox.path(),
        &["mktree", "-z"],
        &format!("040000 tree {tree}\t..\0100644 blob {blob}\tb.rs\0"),
    );
    let commit = sandbox.git(&["commit-tree", &evil, "-p", "HEAD", "-m", "evil"]);
    sandbox.git(&["update-ref", "HEAD", &commit]);
    let error = sandbox
        .repository()
        .export(&sandbox.head(), |_| true)
        .unwrap_err();
    assert!(
        matches!(&error, GitError::Path(path) if path == "../a.rs"),
        "{error}"
    );
}

#[test]
fn an_export_that_wants_nothing_is_empty() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    let export = sandbox.repository().export(&sandbox.head(), |_| false);
    assert!(contents(export.unwrap().path()).is_empty());
}

#[test]
fn files_outside_a_sparse_checkout_are_exported() {
    let sandbox = Sandbox::new(&[("in/a.rs", "a"), ("out/b.rs", "b")]);
    sandbox.git(&["sparse-checkout", "set", "in"]);
    assert!(!sandbox.path().join("out/b.rs").exists());
    let files = exported(&sandbox);
    assert_eq!(files, ["in/a.rs", "out/b.rs"]);
}

#[test]
fn two_names_that_are_one_file_here_are_named_in_the_error() {
    let sandbox = Sandbox::new(&[("one.rs", "a")]);
    sandbox.git(&["config", "core.ignoreCase", "false"]);
    sandbox.add_entry("100644", "one.rs", "ONE.rs");
    sandbox.commit_index();
    let export = sandbox.repository().export(&sandbox.head(), |_| true);
    if sandbox.path().join("ONE.rs").exists() {
        let error = export.unwrap_err();
        assert!(
            matches!(&error, GitError::Path(path) if path == "one.rs"),
            "{error}"
        );
    } else {
        assert!(export.unwrap().path().join("ONE.rs").exists());
    }
}

#[test]
fn a_shallow_clone_is_an_error() {
    let sandbox = Sandbox::new(&[("a.rs", "a")]);
    sandbox.commit();
    let parent = TemporaryFolder::new().unwrap();
    let clone = parent.path().join("clone");
    let url = format!("file://{}", sandbox.path().display());
    git(
        parent.path(),
        &["clone", "--quiet", "--depth=1", &url, "clone"],
    );
    let repository = Repository::open(&clone).unwrap();
    for name in ["HEAD", "main", "HEAD~1"] {
        let error = repository.merge_base(name).unwrap_err();
        assert!(matches!(error, GitError::Shallow), "{error}");
    }
    git(&clone, &["fetch", "--quiet", "--unshallow"]);
    assert!(repository.merge_base("HEAD~1").is_ok());
}

#[test]
fn long_paths_are_exported() {
    let long = format!("{}/a.rs", ["a-folder-with-a-long-name"; 9].join("/"));
    let sandbox = Sandbox::empty();
    sandbox.git(&["config", "core.longPaths", "true"]);
    sandbox.write("a.txt", "a");
    sandbox.add_entry("100644", "a.txt", &long);
    sandbox.commit_index();
    sandbox.git(&["config", "--unset", "core.longPaths"]);
    let export = sandbox
        .repository()
        .export(&sandbox.head(), |path| path == long)
        .unwrap();
    let text = std::fs::read_to_string(export.path().join(&long)).unwrap();
    assert_eq!(text, "a");
}

const LFS_POINTER: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:0\nsize 12\n";

#[test]
fn files_in_git_lfs_are_those_that_git_stores_as_a_pointer() {
    let sandbox = Sandbox::new(&[
        ("a.rs", LFS_POINTER),
        ("b.rs", BODY),
        ("c.txt", LFS_POINTER),
    ]);
    let is_code = |path: &str| path.ends_with(".rs");
    let repository = sandbox.repository();
    let export = repository.export(&sandbox.head(), is_code).unwrap();
    assert_eq!(export.in_git_lfs.iter().collect::<Vec<_>>(), ["a.rs"]);
    sandbox.git(&["mv", "a.rs", "renamed.rs"]);
    sandbox.write("renamed.rs", BODY);
    sandbox.write("pointer.txt", LFS_POINTER);
    sandbox.add_entry("100644", "pointer.txt", "added.rs");
    sandbox.write("added.rs", BODY);
    sandbox.write("planned.rs", BODY);
    sandbox.git(&["add", "--intent-to-add", "planned.rs"]);
    sandbox.write("b.rs", LFS_POINTER);
    let index = repository.index().unwrap();
    let found = repository
        .files_in_git_lfs(&index, &export, is_code)
        .unwrap();
    let expected = ["added.rs", "renamed.rs"];
    let found: Vec<&String> = found.iter().collect();
    assert_eq!(found, expected, "as Git stores them, not as downloaded");
}
