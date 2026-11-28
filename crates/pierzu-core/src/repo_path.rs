//! Paths as findings and fingerprints write them: relative to the repository root, with `/` separators.

use std::fmt;
use std::path::{Component, Path, PathBuf};

/// A path relative to the repository root, written with `/` on every OS (`src/a.rs`), without `.` parts.
///
/// It can only be built by [`RepoPath::new`], which rejects paths that would make a fingerprint depend on
/// the machine or the working directory, so every finding's file is safe to hash.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepoPath(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RepoPathError {
    #[error("empty path: a repository path must name a file")]
    Empty,
    #[error("{}: not relative to the repository root", .0.display())]
    Absolute(PathBuf),
    #[error("{}: `..` is not allowed in a repository path", .0.display())]
    ParentDir(PathBuf),
}

impl RepoPath {
    /// Joins the path's components with `/` (Windows `src\a.rs` → `src/a.rs`; elsewhere `\` is part of a
    /// name) and drops `.` components (`./src/a.rs` → `src/a.rs`). Absolute paths (also `C:a.rs`), `..`
    /// and empty paths are errors. Non-UTF-8 parts are replaced lossily (`U+FFFD`).
    pub fn new(path: impl AsRef<Path>) -> Result<Self, RepoPathError> {
        let path = path.as_ref();
        let mut parts = Vec::new();
        for component in path.components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy()),
                Component::CurDir => {}
                Component::ParentDir => return Err(RepoPathError::ParentDir(path.to_owned())),
                Component::RootDir | Component::Prefix(_) => {
                    return Err(RepoPathError::Absolute(path.to_owned()));
                }
            }
        }
        if parts.is_empty() {
            return Err(RepoPathError::Empty);
        }
        Ok(Self(parts.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RepoPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(path: &str) -> Result<String, RepoPathError> {
        RepoPath::new(path).map(|p| p.as_str().to_owned())
    }

    #[test]
    fn relative_paths_are_kept() {
        assert_eq!(repo("src/a.rs").unwrap(), "src/a.rs");
        assert_eq!(repo("a.rs").unwrap(), "a.rs");
    }

    #[test]
    fn current_dir_parts_are_dropped() {
        assert_eq!(repo("./src/./a.rs").unwrap(), "src/a.rs");
        assert_eq!(repo("src//a.rs").unwrap(), "src/a.rs");
    }

    #[test]
    fn empty_paths_are_rejected() {
        assert_eq!(repo(""), Err(RepoPathError::Empty));
        assert_eq!(repo("."), Err(RepoPathError::Empty));
    }

    #[test]
    fn absolute_paths_are_rejected() {
        assert!(matches!(repo("/src/a.rs"), Err(RepoPathError::Absolute(_))));
    }

    #[test]
    fn parent_dirs_are_rejected() {
        assert!(matches!(
            repo("src/../a.rs"),
            Err(RepoPathError::ParentDir(_))
        ));
        assert!(matches!(repo("../a.rs"), Err(RepoPathError::ParentDir(_))));
    }

    #[test]
    fn errors_name_the_path() {
        assert_eq!(
            repo("../a.rs").unwrap_err().to_string(),
            "../a.rs: `..` is not allowed in a repository path"
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_separators_and_drives() {
        assert_eq!(repo("src\\x\\a.rs").unwrap(), "src/x/a.rs");
        assert!(matches!(
            repo("C:\\repo\\a.rs"),
            Err(RepoPathError::Absolute(_))
        ));
        assert!(matches!(repo("C:a.rs"), Err(RepoPathError::Absolute(_))));
        assert!(matches!(
            repo("\\\\server\\share\\a.rs"),
            Err(RepoPathError::Absolute(_))
        ));
    }

    #[cfg(not(windows))]
    #[test]
    fn backslash_is_part_of_a_name_outside_windows() {
        assert_eq!(repo("a\\b.rs").unwrap(), "a\\b.rs");
    }
}
