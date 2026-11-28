use std::path::PathBuf;

use crate::Commit;

/// Everything that can go wrong while asking git. All of them are tool errors (exit code 2).
///
/// Messages carry their cause, so printing one error is enough (same convention as `pierzu-lang`).
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("cannot run git: it is not installed or not on PATH")]
    GitNotFound,
    #[error("cannot run git: {cause}")]
    Spawn { cause: std::io::Error },
    #[error("`git {command}` failed in {}: {message}", repo.display())]
    Failed {
        repo: PathBuf,
        command: String,
        message: String,
    },
    #[error("the repository path is empty")]
    EmptyRepoPath,
    #[error("{} is inside a git repository but is not its root; pass the root directory", repo.display())]
    NotRepositoryRoot { repo: PathBuf },
    #[error("`{rev}` does not name a commit (expected a branch, tag or commit ID)")]
    InvalidRevision { rev: String },
    #[error(
        "base ref `{base}` does not exist; check its name or fetch it first \
         (with actions/checkout, `fetch-depth: 0` fetches all branches)"
    )]
    MissingBaseRef { base: String },
    #[error(
        "no merge-base between `{base}` and HEAD because the clone is shallow; fetch the full history \
         (with actions/checkout, set `fetch-depth: 0`)"
    )]
    ShallowClone { base: String },
    #[error("no merge-base between `{base}` and HEAD: their histories are unrelated")]
    UnrelatedHistories { base: String },
    #[error("`{path}` is a submodule at {commit}: it has no file contents in this repository")]
    Submodule { path: String, commit: Commit },
    #[error("{}: cannot write the files of a commit there: {cause}", dest.display())]
    Export {
        dest: PathBuf,
        cause: std::io::Error,
    },
    #[error("unexpected output from `git {command}`: {detail}")]
    UnexpectedOutput {
        command: &'static str,
        detail: String,
    },
}
