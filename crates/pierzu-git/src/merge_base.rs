//! The commit a pull request branched from.

use crate::repo::first_line;
use crate::{Commit, GitError, Repo};

impl Repo {
    /// The merge-base of `base` (a branch, tag or commit) and `HEAD`.
    ///
    /// Errors clearly when `base` doesn't exist ([`GitError::MissingBaseRef`]) and when the two have no common
    /// commit, telling a shallow clone ([`GitError::ShallowClone`], the usual CI case) from unrelated histories.
    pub fn merge_base(&self, base: &str) -> Result<Commit, GitError> {
        let base_commit = self
            .resolve_commit(base)?
            .ok_or_else(|| GitError::MissingBaseRef {
                base: base.to_owned(),
            })?;

        let args = ["merge-base", base_commit.id(), "HEAD"];
        let output = self.run(&args)?;
        if output.status.success() {
            return Ok(Commit(first_line(&output.stdout)));
        }
        // `git merge-base` exits with 1 when there is no common commit, and 128 or 129 for real errors. Stderr
        // isn't looked at: it may hold unrelated output (`GIT_TRACE`, warnings).
        if output.status.code() == Some(1) {
            let base = base.to_owned();
            return Err(if self.is_shallow()? {
                GitError::ShallowClone { base }
            } else {
                GitError::UnrelatedHistories { base }
            });
        }
        Err(self.failed(&args, &output))
    }

    /// Whether a tracked file differs from `HEAD` in the working tree or the index. Untracked files (build
    /// output, reports) and submodules don't count; the index is not refreshed.
    pub fn has_uncommitted_changes(&self) -> Result<bool, GitError> {
        let stdout = self.run_ok(&[
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
            "--ignore-submodules",
        ])?;
        Ok(!stdout.is_empty())
    }

    fn is_shallow(&self) -> Result<bool, GitError> {
        let stdout = self.run_ok(&["rev-parse", "--is-shallow-repository"])?;
        Ok(first_line(&stdout) == "true")
    }
}
