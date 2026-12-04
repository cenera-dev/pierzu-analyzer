use std::path::Path;

pub fn lock_path(folder: &Path) -> std::path::PathBuf {
    folder.join(".lock")
}
