//! Git access: merge-base, changed files and lines.
//!
//! Runs the `git` binary (`std::process::Command`, git 2.15 or newer) in a [`Repo`] opened at its root. Paths in
//! results are relative to the repository root and use `/` separators on every platform.

mod diff;
mod error;
mod exclude;
mod export;
mod merge_base;
mod repo;

pub use diff::{ChangeKind, ChangedFile, Diff, FileType, LineCounts};
pub use error::GitError;
pub use exclude::{Exclusion, exclusion};
pub use repo::{Commit, REPO_ENV_VARS, Repo};
