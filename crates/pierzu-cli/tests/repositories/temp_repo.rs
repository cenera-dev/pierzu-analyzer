//! Repositories under Cargo's test temp directory, built from inline file contents and removed on drop.

use std::path::{Path, PathBuf};

pub struct TempRepo {
    path: PathBuf,
}

impl TempRepo {
    /// Pierzu only looks for `.git`, so an empty one is enough.
    pub fn new(name: &str) -> Self {
        let path = fresh_dir(name);
        std::fs::create_dir_all(path.join(".git")).unwrap();
        TempRepo { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&self, path: &str, contents: impl AsRef<[u8]>) {
        let full = self.path.join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, contents).unwrap();
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// Test names are unique, so the name is enough; a crashed run's leftovers are removed first.
fn fresh_dir(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pierzu-{name}"));
    let _ = std::fs::remove_dir_all(&path);
    path
}
