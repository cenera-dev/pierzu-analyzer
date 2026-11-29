//! pierzu-git against real temporary repositories.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

mod support;

use std::path::Path;

use pierzu_git::{GitError, Repo};
use support::TempRepo;

fn repo_with_a_commit(name: &str, file: &str) -> TempRepo {
    let repo = TempRepo::new(name);
    repo.write(file, "a\n");
    repo.commit("base");
    repo
}

#[test]
fn head_is_the_checked_out_commit() {
    let temp = repo_with_a_commit("head", "a.txt");
    let head = Repo::open(temp.path()).unwrap().head().unwrap();
    assert_eq!(head, Some(temp.git(&["rev-parse", "HEAD"])));
}

#[test]
fn there_is_no_head_before_the_first_commit() {
    let temp = TempRepo::new("unborn");
    let head = Repo::open(temp.path()).unwrap().head().unwrap();
    assert_eq!(head, None);
}

#[test]
fn only_a_working_tree_root_opens() {
    let repo = repo_with_a_commit("subdir", "sub/a.txt");
    repo.git(&["clone", "--quiet", "--bare", ".", "bare.git"]);
    for dir in [
        repo.path().join("sub"),
        repo.path().join(".git"),
        repo.path().join(".git").join("refs"),
        repo.path().join("bare.git"),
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
