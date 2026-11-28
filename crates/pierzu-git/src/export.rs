//! A commit's files written to a folder of their own, to analyze them as they were.

use std::path::Path;

use crate::{Commit, GitError, Repo};

impl Repo {
    /// Writes the files of `commit` under `dest`, which must not exist yet, through a temporary index in
    /// `dest/.git/`: the repository's working tree and index are not touched. The `.git` folder stays, so `dest`
    /// reads as a repository root to tools that look for one.
    pub fn export(&self, commit: &Commit, dest: &Path) -> Result<(), GitError> {
        let git_dir = dest.join(".git");
        std::fs::create_dir(dest)
            .and_then(|()| std::fs::create_dir(&git_dir))
            .map_err(|cause| GitError::Export {
                dest: dest.to_path_buf(),
                cause,
            })?;
        let index = git_dir.join("index");
        self.run_ok_with_index(&["read-tree", commit.id()], &index)?;
        let dest_text = dest.to_str().ok_or_else(|| GitError::Export {
            dest: dest.to_path_buf(),
            cause: std::io::Error::other("the path is not valid UTF-8"),
        })?;
        let prefix = format!("--prefix={dest_text}/");
        // The user's line-ending conversion must not make the files differ between machines, and large files
        // stored elsewhere (LFS) stay as their pointers: they are never source code Pierzu reads.
        let checkout = [
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.eol=lf",
            "-c",
            "filter.lfs.smudge=",
            "-c",
            "filter.lfs.process=",
            "-c",
            "filter.lfs.required=false",
            "checkout-index",
            "--all",
            "--force",
            &prefix,
        ];
        self.run_ok_with_index(&checkout, &index)?;
        Ok(())
    }
}
