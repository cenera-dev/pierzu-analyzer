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

/// The folder that bounds name lookups for `path`: the root of the git repository that contains it (the nearest
/// folder holding `.git`, a directory or a worktree's file), or else `path` itself when it is a folder and its
/// parent when it is a file.
pub fn project_root(path: &Path) -> PathBuf {
    let Some(path) = normalize(path) else {
        return path.to_path_buf();
    };
    let start = if path.is_dir() {
        path.as_path()
    } else {
        path.parent().unwrap_or(&path)
    };
    start
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(start)
        .to_path_buf()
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
