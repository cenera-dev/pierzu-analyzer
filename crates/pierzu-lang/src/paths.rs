//! Path helpers that keep names and reports independent of where Pierzu runs from.

use std::path::{Component, Path, PathBuf};

/// `path` made absolute (against the current directory) with `.` and `..` resolved lexically, without touching
/// the file system or following links. `None` when `..` climbs above the root (on Windows `absolute` already
/// stops there) or the current directory is unknown.
pub(crate) fn normalize(path: &Path) -> Option<PathBuf> {
    let absolute = std::path::absolute(path).ok()?;
    let mut normal = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normal.pop() {
                    return None;
                }
            }
            other => normal.push(other),
        }
    }
    Some(normal)
}

/// Just the file name of `path`; empty when it has none.
pub(crate) fn file_name_only(path: &Path) -> PathBuf {
    path.file_name().map(PathBuf::from).unwrap_or_default()
}

/// The names in `path` (lossy for non-Unicode names), without roots, prefixes, `.` or `..`.
pub(crate) fn normal_parts(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

/// `path` relative to `root`, both normalized; `None` when `path` is not below `root`.
pub(crate) fn relative_to(path: &Path, root: &Path) -> Option<PathBuf> {
    let path = normalize(path)?;
    Some(path.strip_prefix(normalize(root)?).ok()?.to_path_buf())
}

/// Where an analyzed path sits.
pub(crate) struct Location {
    /// See [`project_root`].
    pub(crate) project_root: PathBuf,
    pub(crate) in_repository: bool,
    /// From `project_root` to the path; empty when the path is the project root.
    pub(crate) from_project_root: PathBuf,
}

/// `None` when the path can't be made absolute (see [`normalize`]).
pub(crate) fn locate(path: &Path) -> Option<Location> {
    let path = normalize(path)?;
    let start = if path.is_dir() {
        path.as_path()
    } else {
        path.parent().unwrap_or(&path)
    };
    let repository = start.ancestors().find(|dir| dir.join(".git").exists());
    let project_root = repository.unwrap_or(start).to_path_buf();
    let from_project_root = path.strip_prefix(&project_root).ok()?.to_path_buf();
    Some(Location {
        in_repository: repository.is_some(),
        project_root,
        from_project_root,
    })
}

/// The folder that bounds name lookups for `path` and that finding paths are relative to: the root of the git
/// repository that contains it (the nearest folder holding `.git`, a directory or a worktree's file), or else
/// `path` itself when it is a folder and its parent when it is a file.
pub fn project_root(path: &Path) -> PathBuf {
    locate(path).map_or_else(|| path.to_path_buf(), |location| location.project_root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_resolves_dots_lexically() {
        let base = std::path::absolute("base").unwrap();
        assert_eq!(
            normalize(Path::new("base/a/../b/./c.rs")),
            Some(base.join("b").join("c.rs"))
        );
        let too_high = "../".repeat(base.components().count() + 1);
        // Unix gives `None`; Windows' `absolute` already stops at the drive root. Never a `..` either way.
        let climbed = normalize(Path::new(&too_high));
        assert!(climbed.is_none_or(|path| !path.components().any(|c| c == Component::ParentDir)));
    }
}
