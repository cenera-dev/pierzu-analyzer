//! An opened repository, running `git` in it and turning its failures into [`GitError`]s.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::GitError;

/// Variables that make git look at another repository than `-C <root>` (set inside git hooks, for example).
/// The repository is always the one the caller opened, so they are cleared. Public only for this crate's tests.
#[doc(hidden)]
pub const REPO_ENV_VARS: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
];

/// The working tree root of a git repository.
#[derive(Debug, Clone)]
pub struct Repo {
    root: PathBuf,
}

impl Repo {
    /// A subdirectory of a repository, a plain directory inside another checkout, a `.git` directory and a bare
    /// repository are errors ([`GitError::NotRepositoryRoot`]) instead of silently using another directory.
    pub fn open(root: &Path) -> Result<Repo, GitError> {
        if root.as_os_str().is_empty() {
            return Err(GitError::EmptyRepoPath);
        }
        let repo = Repo {
            root: root.to_path_buf(),
        };
        // `--show-cdup` prints the way up to the root: nothing when we are at the root. It also prints nothing
        // outside any working tree (in `.git` or a bare repository), which `--is-inside-work-tree` rules out.
        let answer = repo.run_ok(&["rev-parse", "--is-inside-work-tree", "--show-cdup"])?;
        let answer = String::from_utf8_lossy(&answer);
        let mut lines = answer.lines().map(str::trim);
        let in_work_tree = lines.next() == Some("true");
        if in_work_tree && lines.next().unwrap_or_default().is_empty() {
            Ok(repo)
        } else {
            Err(GitError::NotRepositoryRoot { repo: repo.root })
        }
    }

    /// The ID of the checked-out commit; `None` before the first one.
    pub fn head(&self) -> Result<Option<String>, GitError> {
        let args = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
        let output = self.run(&args)?;
        if output.status.success() {
            let id = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            Ok(Some(id))
        } else if output.status.code() == Some(1) {
            Ok(None)
        } else {
            Err(self.failed(&args, &output))
        }
    }

    /// Runs `git -C <root> <args>` and returns its output whatever the exit status. Messages are in English
    /// (`LC_ALL=C`).
    fn run(&self, args: &[&str]) -> Result<Output, GitError> {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(&self.root)
            .args(args)
            .env("LC_ALL", "C");
        for var in REPO_ENV_VARS {
            command.env_remove(var);
        }
        command.output().map_err(spawn_error)
    }

    fn run_ok(&self, args: &[&str]) -> Result<Vec<u8>, GitError> {
        let output = self.run(args)?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(self.failed(args, &output))
        }
    }

    /// The error for a git command that exited with an error: its stderr, or its exit status when stderr is
    /// empty.
    fn failed(&self, args: &[&str], output: &Output) -> GitError {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        GitError::Failed {
            repo: self.root.clone(),
            command: args.join(" "),
            message: if stderr.is_empty() {
                output.status.to_string()
            } else {
                stderr
            },
        }
    }
}

fn spawn_error(cause: std::io::Error) -> GitError {
    if cause.kind() == std::io::ErrorKind::NotFound {
        GitError::GitNotFound
    } else {
        GitError::Spawn { cause }
    }
}
