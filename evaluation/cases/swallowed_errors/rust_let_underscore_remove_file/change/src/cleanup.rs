use std::path::Path;

pub fn lock_path(folder: &Path) -> std::path::PathBuf {
    folder.join(".lock")
}

pub fn release_lock(folder: &Path) {
    let _ = std::fs::remove_file(lock_path(folder));
}
