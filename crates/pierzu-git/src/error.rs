use std::path::PathBuf;

/// Everything that can go wrong while asking git.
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
}
