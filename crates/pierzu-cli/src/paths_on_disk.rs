//! Paths compared as the disk compares them.

use pierzu_core::RepoPath;
use std::collections::HashSet;

/// Two paths that Git writes with another case are one where the disk does not tell them apart.
pub fn as_on_disk(path: &str) -> String {
    if cfg!(any(windows, target_os = "macos")) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

#[derive(Debug, Default)]
pub struct PathsOnDisk(HashSet<String>);

impl PathsOnDisk {
    pub fn contains(&self, path: &str) -> bool {
        !self.0.is_empty() && self.0.contains(&as_on_disk(path))
    }

    pub fn has(&self, file: &RepoPath) -> bool {
        self.contains(file.as_str())
    }
}

impl<'a> FromIterator<&'a str> for PathsOnDisk {
    fn from_iter<T: IntoIterator<Item = &'a str>>(paths: T) -> Self {
        Self(paths.into_iter().map(as_on_disk).collect())
    }
}

impl<'a> FromIterator<&'a RepoPath> for PathsOnDisk {
    fn from_iter<T: IntoIterator<Item = &'a RepoPath>>(paths: T) -> Self {
        paths.into_iter().map(RepoPath::as_str).collect()
    }
}
