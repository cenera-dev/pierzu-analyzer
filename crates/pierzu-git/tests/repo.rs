//! pierzu-git against real temporary repositories.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

mod support;

use std::path::Path;

use pierzu_git::{
    ChangeKind, ChangedFile, Diff, Exclusion, FileType, GitError, LineCounts, Repo, exclusion,
};
use support::TempRepo;

fn lines(added: usize, deleted: usize) -> Option<LineCounts> {
    Some(LineCounts { added, deleted })
}

fn regular(path: &str, kind: ChangeKind, lines: Option<LineCounts>) -> ChangedFile {
    ChangedFile {
        path: path.to_owned(),
        kind,
        file_type: FileType::Regular,
        lines,
    }
}

fn find<'a>(files: &'a [ChangedFile], path: &str) -> &'a ChangedFile {
    files
        .iter()
        .find(|file| file.path == path)
        .unwrap_or_else(|| panic!("{path} not in {files:?}"))
}

fn open(repo: &TempRepo) -> Repo {
    Repo::open(repo.path()).unwrap()
}

/// The changes on the checked-out branch since it left `main`.
fn diff_from_main(repo: &TempRepo) -> Diff {
    let repo = open(repo);
    let base = repo.merge_base("main").unwrap();
    repo.changed_files(&base).unwrap()
}

/// `main` with one commit, then branch `feature` checked out.
fn repo_with_feature_branch<P: AsRef<str>, C: AsRef<[u8]>>(
    name: &str,
    files: impl IntoIterator<Item = (P, C)>,
) -> TempRepo {
    let repo = TempRepo::new(name);
    for (path, contents) in files {
        repo.write(path.as_ref(), contents);
    }
    repo.commit("base");
    repo.git(&["checkout", "--quiet", "-b", "feature"]);
    repo
}

/// `feature` and `main` each got one commit after `feature` branched; `feature` is checked out.
fn diverged_repo(name: &str) -> TempRepo {
    let repo = repo_with_feature_branch(name, [("a.txt", "a\n")]);
    repo.write("feature.txt", "feature\n");
    repo.commit("feature work");
    repo.git(&["checkout", "--quiet", "main"]);
    repo.write("main.txt", "main moved on\n");
    repo.commit("main work");
    repo.git(&["checkout", "--quiet", "feature"]);
    repo
}

fn assert_invalid_revision<T: std::fmt::Debug>(result: Result<T, GitError>, rev: &str) {
    assert!(
        matches!(result, Err(GitError::InvalidRevision { .. })),
        "{rev}: {result:?}"
    );
}

#[test]
fn lists_added_modified_and_deleted_files_with_line_counts() {
    let repo = repo_with_feature_branch(
        "kinds",
        [
            ("src/lib.rs", "fn a() {}\nfn b() {}\nfn c() {}\n"),
            ("old.txt", "one\ntwo\n"),
        ],
    );
    repo.write(
        "src/lib.rs",
        "fn a() {}\nfn b2() {}\nfn c() {}\nfn d() {}\n",
    );
    repo.remove("old.txt");
    repo.write("docs/new file.md", "# Title\n\ntext\n");
    repo.commit("change");

    assert_eq!(
        diff_from_main(&repo),
        Diff {
            files: vec![
                regular("docs/new file.md", ChangeKind::Added, lines(3, 0)),
                regular("old.txt", ChangeKind::Deleted, lines(0, 2)),
                regular("src/lib.rs", ChangeKind::Modified, lines(2, 1)),
            ],
            renames_skipped: false,
        }
    );
}

#[test]
fn binary_files_have_no_line_counts() {
    let repo = repo_with_feature_branch("binary", [("logo.png", "\0\x01\x02")]);
    repo.write("logo.png", b"\0\x03\x04\x05");
    repo.write("new.bin", b"\0\0\0");
    repo.commit("binary");

    let files = diff_from_main(&repo).files;

    assert_eq!(files.len(), 2);
    assert!(files.iter().all(ChangedFile::is_binary), "{files:?}");
    assert_eq!(find(&files, "logo.png").kind, ChangeKind::Modified);
    assert_eq!(find(&files, "new.bin").kind, ChangeKind::Added);
}

#[test]
fn renamed_file_keeps_its_old_path_and_counts_only_edits() {
    let body = "line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8\n";
    let repo = repo_with_feature_branch("rename", [("src/old_name.rs", body)]);
    repo.remove("src/old_name.rs");
    repo.write("src/new_name.rs", format!("{body}line 9\n"));
    repo.commit("rename");

    assert_eq!(
        diff_from_main(&repo).files,
        vec![regular(
            "src/new_name.rs",
            ChangeKind::Renamed {
                from: "src/old_name.rs".to_owned()
            },
            lines(1, 0)
        )]
    );
}

#[test]
fn too_many_renames_are_reported_as_skipped() {
    // Git's rename limit is 1000: more than 1000 × 1000 source/destination pairs skips detection. New names
    // differ from old ones, since git matches same-name moves before it checks the limit.
    let count = 1001;
    let repo = repo_with_feature_branch(
        "rename-limit",
        (0..count).map(|i| {
            (
                format!("old/a{i}.txt"),
                format!("file {i}\na\nb\nc\nd\ne\nf\n"),
            )
        }),
    );
    for i in 0..count {
        repo.remove(&format!("old/a{i}.txt"));
        repo.write(
            &format!("new/b{i}.txt"),
            format!("file {i}\na\nb\nc\nd\ne\nf\ng\n"),
        );
    }
    repo.commit("move and edit everything");

    let diff = diff_from_main(&repo);
    assert!(diff.renames_skipped);
    assert_eq!(diff.files.len(), 2 * count);
}

#[test]
fn symlinks_and_submodules_are_their_own_file_types() {
    let temp = repo_with_feature_branch("types", [("a.txt", "a\n")]);
    let base = temp.git(&["rev-parse", "HEAD"]);
    // A symlink's blob is its target path.
    temp.write("link-target.tmp", "a.txt");
    let target = temp.hash_blob("link-target.tmp");
    temp.remove("link-target.tmp");
    temp.add_index_entry("120000", &target, "link");
    // A gitlink only records a commit ID; any ID will do.
    temp.add_index_entry("160000", &base, "vendor/lib");
    temp.commit_index("add a symlink and a submodule");

    let files = diff_from_main(&temp).files;
    assert_eq!(find(&files, "link").file_type, FileType::Symlink);
    assert_eq!(find(&files, "vendor/lib").file_type, FileType::Submodule);
    assert_eq!(
        exclusion(find(&files, "vendor/lib"), |_| false),
        Some(Exclusion::Submodule)
    );

    let repo = open(&temp);
    let head = repo.commit("HEAD").unwrap();
    assert_eq!(repo.read_file(&head, "link").unwrap(), b"a.txt");
    let error = repo.read_file(&head, "vendor/lib").unwrap_err();
    assert!(
        matches!(&error, GitError::Submodule { path, .. } if path == "vendor/lib"),
        "{error:?}"
    );
}

#[test]
fn diff_starts_at_the_merge_base_not_at_the_base_tip() {
    let temp = diverged_repo("diverged");
    let repo = open(&temp);
    let branch_point = repo.commit("feature~1").unwrap();

    let base = repo.merge_base("main").unwrap();
    assert_eq!(base, branch_point);
    let paths: Vec<_> = repo
        .changed_files(&base)
        .unwrap()
        .files
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(paths, ["feature.txt"]);
}

#[test]
fn identical_trees_have_no_changed_files() {
    let repo = repo_with_feature_branch("empty", [("a.txt", "a\n")]);
    assert_eq!(diff_from_main(&repo).files, vec![]);
}

#[test]
fn missing_base_ref_is_a_clear_error() {
    let repo = repo_with_feature_branch("missing", [("a.txt", "a\n")]);
    let error = open(&repo).merge_base("origin/main").unwrap_err();
    assert!(
        matches!(&error, GitError::MissingBaseRef { base } if base == "origin/main"),
        "{error:?}"
    );
    assert!(error.to_string().contains("origin/main"), "{error}");
}

#[test]
fn revisions_that_are_not_one_commit_are_rejected() {
    let temp = repo_with_feature_branch("option", [("a.txt", "a\n")]);
    let repo = open(&temp);
    // An option, nothing, ranges, a tree, a blob.
    for rev in [
        "--output=x",
        "",
        "main..HEAD",
        "main...HEAD",
        "HEAD^{tree}",
        "HEAD:a.txt",
    ] {
        assert_invalid_revision(repo.merge_base(rev), rev);
        assert_invalid_revision(repo.commit(rev), rev);
    }
    assert_invalid_revision(repo.commit("no-such-branch"), "no-such-branch");
}

#[test]
fn only_a_working_tree_root_opens() {
    let repo = repo_with_feature_branch("subdir", [("sub/a.txt", "a\n")]);
    let bare = TempRepo::clone_from(&repo, "bare", &["--bare"]);
    for dir in [
        repo.path().join("sub"),
        repo.path().join(".git"),
        repo.path().join(".git").join("refs"),
        bare.path().to_path_buf(),
    ] {
        let result = Repo::open(&dir);
        assert!(
            matches!(result, Err(GitError::NotRepositoryRoot { .. })),
            "{}: {result:?}",
            dir.display()
        );
    }
    let result = Repo::open(Path::new(""));
    assert!(matches!(result, Err(GitError::EmptyRepoPath)), "{result:?}");
}

#[test]
fn not_a_repository_is_a_git_failure() {
    let dir = std::env::temp_dir().join(format!("pierzu-git-norepo-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let result = Repo::open(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    // A temp directory inside a checkout of its own is "not the root" instead.
    assert!(
        matches!(
            result,
            Err(GitError::Failed { .. } | GitError::NotRepositoryRoot { .. })
        ),
        "{result:?}"
    );
}

#[test]
fn unrelated_histories_have_no_merge_base() {
    let repo = repo_with_feature_branch("unrelated", [("a.txt", "a\n")]);
    repo.git(&["checkout", "--quiet", "--orphan", "other"]);
    repo.commit("unrelated root");

    let error = open(&repo).merge_base("main").unwrap_err();
    assert!(
        matches!(error, GitError::UnrelatedHistories { .. }),
        "{error:?}"
    );
}

#[test]
fn shallow_clone_without_merge_base_suggests_full_fetch() {
    let origin = diverged_repo("shallow-origin");
    let clone = TempRepo::clone_from(
        &origin,
        "shallow-clone",
        &["--depth=1", "--no-single-branch"],
    );
    let error = open(&clone).merge_base("origin/main").unwrap_err();
    assert!(matches!(error, GitError::ShallowClone { .. }), "{error:?}");
    assert!(error.to_string().contains("fetch-depth: 0"), "{error}");
}

#[test]
fn reads_a_file_at_a_commit() {
    let temp = repo_with_feature_branch("read", [("src/gen.rs", "// @generated\nfn a() {}\n")]);
    temp.write("src/gen.rs", "fn b() {}\n");
    temp.commit("edit");
    let repo = open(&temp);
    let base = repo.merge_base("main").unwrap();
    let head = repo.commit("HEAD").unwrap();

    assert_eq!(
        repo.read_file(&base, "src/gen.rs").unwrap(),
        b"// @generated\nfn a() {}\n"
    );
    assert_eq!(repo.read_file(&head, "src/gen.rs").unwrap(), b"fn b() {}\n");
    assert!(matches!(
        repo.read_file(&head, "missing.rs"),
        Err(GitError::Failed { .. })
    ));
}

#[test]
fn exclusions_apply_to_a_real_diff() {
    let temp = repo_with_feature_branch("exclusions", [("src/lib.rs", "fn a() {}\n")]);
    temp.write("Cargo.lock", "# lock\n");
    temp.write("fixtures/CX-01/input.rs", "fn f() {}\n");
    temp.write("src/gen.rs", "// @generated\nfn g() {}\n");
    temp.write("src/lib.rs", "fn a() {}\nfn b() {}\n");
    temp.write("icon.ico", b"\0\x01");
    temp.commit("mixed");

    let repo = open(&temp);
    let head = repo.commit("HEAD").unwrap();
    let files = diff_from_main(&temp).files;
    let is_generated = |file: &ChangedFile| {
        repo.read_file(&head, &file.path)
            .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains("@generated"))
    };
    let reasons: Vec<_> = files
        .iter()
        .map(|file| (file.path.as_str(), exclusion(file, is_generated)))
        .collect();

    assert_eq!(
        reasons,
        [
            ("Cargo.lock", Some(Exclusion::CargoLock)),
            ("fixtures/CX-01/input.rs", Some(Exclusion::Fixture)),
            ("icon.ico", Some(Exclusion::Binary)),
            ("src/gen.rs", Some(Exclusion::Generated)),
            ("src/lib.rs", None),
        ]
    );
}

#[test]
fn exports_a_commit_without_touching_the_working_tree_or_index() {
    let repo = repo_with_feature_branch("export", [("src/a.rs", "old\n"), ("docs/b.md", "b\n")]);
    repo.write("src/a.rs", "new\n");
    repo.write("src/c.rs", "c\n");
    repo.commit("feature work");
    repo.write("src/a.rs", "uncommitted\n");
    repo.git(&["add", "src/a.rs"]);
    let opened = open(&repo);
    let base = opened.merge_base("main").unwrap();
    let dest = repo.path().with_extension("exported");
    let _ = std::fs::remove_dir_all(&dest);

    opened.export(&base, &dest).unwrap();

    assert_eq!(
        std::fs::read_to_string(dest.join("src/a.rs")).unwrap(),
        "old\n"
    );
    assert_eq!(
        std::fs::read_to_string(dest.join("docs/b.md")).unwrap(),
        "b\n"
    );
    assert!(!dest.join("src/c.rs").exists());
    assert!(dest.join(".git").is_dir());
    assert_eq!(
        std::fs::read_to_string(repo.path().join("src/a.rs")).unwrap(),
        "uncommitted\n"
    );
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "src/a.rs");
    std::fs::remove_dir_all(&dest).unwrap();
}
