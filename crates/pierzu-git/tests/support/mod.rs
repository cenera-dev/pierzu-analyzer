//! Temporary repositories, plus what only pierzu-git's own tests need: hand-made index entries.

mod temp_repo;

pub use temp_repo::TempRepo;

impl TempRepo {
    /// Commits the index as it is, without staging the working tree.
    pub fn commit_index(&self, message: &str) {
        self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    /// Writes `path`'s contents as a blob and returns its ID, leaving the index alone.
    pub fn hash_blob(&self, path: &str) -> String {
        self.git(&["hash-object", "-w", "--", path])
    }

    /// Writes an index entry directly, so symlinks and gitlinks work on every platform.
    pub fn add_index_entry(&self, mode: &str, id: &str, path: &str) {
        let cacheinfo = format!("{mode},{id},{path}");
        self.git(&["update-index", "--add", "--cacheinfo", &cacheinfo]);
    }
}
