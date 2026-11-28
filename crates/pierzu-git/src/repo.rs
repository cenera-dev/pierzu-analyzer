//! An opened repository, running `git` in it and turning its failures into [`GitError`]s.

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::{FileType, GitError};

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

/// User config that would make results differ between machines, overridden on every command: the user's
/// attribute file and the big-file threshold (both decide which files are binary), and `diff.relative`.
/// System attributes are turned off with `GIT_ATTR_NOSYSTEM`, which has no config equivalent.
const PINNED_CONFIG: &[&str] = &[
    "-c",
    "core.attributesFile=",
    "-c",
    "core.bigFileThreshold=512m",
    "-c",
    "diff.relative=false",
];

/// A full commit ID that git resolved in a [`Repo`]. Only this crate makes them, so a `Commit` never needs
/// checking again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(pub(crate) String);

impl Commit {
    pub fn id(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Commit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The working tree root of a git repository. All paths in results are relative to it, with `/` separators.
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

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The commit `rev` (a branch, tag or commit ID, such as `HEAD`) names.
    ///
    /// A revision that names nothing, something other than a commit (a tree, a blob), or that git would read as
    /// an option or a range, is [`GitError::InvalidRevision`].
    pub fn commit(&self, rev: &str) -> Result<Commit, GitError> {
        self.resolve_commit(rev)?
            .ok_or_else(|| invalid_revision(rev))
    }

    /// The contents of `path` (relative to the root, `/` separators) at `commit`; for a symlink, its target.
    ///
    /// Use the merge-base for a deleted file and `HEAD` for any other, for example to check whether a changed file
    /// is generated (see [`exclusion`](crate::exclusion)). A submodule has no contents in this repository:
    /// [`GitError::Submodule`].
    pub fn read_file(&self, commit: &Commit, path: &str) -> Result<Vec<u8>, GitError> {
        let object = format!("{commit}:{path}");
        let args = ["cat-file", "blob", object.as_str()];
        let output = self.run(&args)?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        // `cat-file` only says "bad file" for a submodule; the tree entry's mode tells.
        let entry = self.run_ok(&["ls-tree", commit.id(), "--", path])?;
        let mode = entry.split(|&byte| byte == b' ').next().unwrap_or_default();
        if FileType::from_mode(&String::from_utf8_lossy(mode)) == FileType::Submodule {
            Err(GitError::Submodule {
                path: path.to_owned(),
                commit: commit.clone(),
            })
        } else {
            Err(self.failed(&args, &output))
        }
    }

    /// Whether `path` (relative to the root, `/` separators) exists at `commit`.
    pub fn contains(&self, commit: &Commit, path: &str) -> Result<bool, GitError> {
        let entry = self.run_ok(&["ls-tree", commit.id(), "--", path])?;
        Ok(!entry.is_empty())
    }

    /// Runs `git -C <root> <args>` with [`PINNED_CONFIG`] and returns its output whatever the exit status.
    ///
    /// Messages are in English (`LC_ALL=C`) so warnings can be recognised.
    pub(crate) fn run(&self, args: &[&str]) -> Result<Output, GitError> {
        self.command(args).output().map_err(spawn_error)
    }

    /// [`run_ok`](Self::run_ok) on the index file `index` instead of the repository's own.
    pub(crate) fn run_ok_with_index(
        &self,
        args: &[&str],
        index: &Path,
    ) -> Result<Vec<u8>, GitError> {
        let output = self
            .command(args)
            .env("GIT_INDEX_FILE", index)
            .output()
            .map_err(spawn_error)?;
        self.stdout_of_success(args, output)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(&self.root)
            .args(PINNED_CONFIG)
            .args(args)
            .env("LC_ALL", "C")
            .env("GIT_ATTR_NOSYSTEM", "1");
        for var in REPO_ENV_VARS {
            command.env_remove(var);
        }
        command
    }

    pub(crate) fn run_ok(&self, args: &[&str]) -> Result<Vec<u8>, GitError> {
        let output = self.run(args)?;
        self.stdout_of_success(args, output)
    }

    fn stdout_of_success(&self, args: &[&str], output: Output) -> Result<Vec<u8>, GitError> {
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(self.failed(args, &output))
        }
    }

    /// The error for a git command that exited with an error: its stderr, or its exit status when stderr is
    /// empty.
    pub(crate) fn failed(&self, args: &[&str], output: &Output) -> GitError {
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

    /// Like [`Repo::commit`], but `None` when `rev` names nothing (so callers can say what was missing).
    pub(crate) fn resolve_commit(&self, rev: &str) -> Result<Option<Commit>, GitError> {
        // `-` would be read as an option (`--end-of-options` needs git 2.24); `--verify` gives ranges no clear
        // error of their own.
        if rev.is_empty() || rev.starts_with('-') || rev.contains("..") {
            return Err(invalid_revision(rev));
        }
        if let Some(id) = self.verify(&format!("{rev}^{{commit}}"))? {
            return Ok(Some(Commit(id)));
        }
        match self.verify(rev)? {
            Some(_) => Err(invalid_revision(rev)),
            None => Ok(None),
        }
    }

    /// `git rev-parse --verify --quiet <spec>`: the object ID, or `None` when `spec` doesn't resolve (exit 1).
    /// Other failures are reported as they are.
    fn verify(&self, spec: &str) -> Result<Option<String>, GitError> {
        let args = ["rev-parse", "--verify", "--quiet", spec];
        let output = self.run(&args)?;
        if output.status.success() {
            Ok(Some(first_line(&output.stdout)))
        } else if output.status.code() == Some(1) {
            Ok(None)
        } else {
            Err(self.failed(&args, &output))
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

fn invalid_revision(rev: &str) -> GitError {
    GitError::InvalidRevision {
        rev: rev.to_owned(),
    }
}

pub(crate) fn first_line(stdout: &[u8]) -> String {
    String::from_utf8_lossy(stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned()
}
