//! Git access: which commit is checked out.
//!
//! Runs the `git` binary (`std::process::Command`, git 2.15 or newer) in a [`Repo`] opened at its root.

mod error;
mod repo;

pub use error::GitError;
pub use repo::{REPO_ENV_VARS, Repo};
