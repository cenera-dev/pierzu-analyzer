use rayon::prelude::*;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const ATTEMPTS: u32 = 1000;

/// A new folder that is deleted with everything in it when this value is dropped.
#[derive(Debug)]
pub struct TemporaryFolder {
    path: PathBuf,
}

impl TemporaryFolder {
    pub fn new() -> Result<Self, Error> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let parent = std::path::absolute(std::env::temp_dir())?;
        for _ in 0..ATTEMPTS {
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!("pierzu-{}-{number}", std::process::id()));
            match create_private(&path) {
                Ok(()) => return Ok(Self { path }),
                // A run that was killed left it, with the same process number.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(Error::other("no free name for a temporary folder"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TemporaryFolder {
    /// Deleting a file is slow on some systems, so the files go first, many at once. Those that are left,
    /// `remove_dir_all` tries again, and tells when it cannot.
    fn drop(&mut self) {
        let mut files = Vec::new();
        add_files(&self.path, &mut files);
        let left = files
            .par_iter()
            .filter(|file| std::fs::remove_file(file).is_err())
            .count();
        if let Err(error) = std::fs::remove_dir_all(&self.path) {
            let path = self.path.display();
            eprintln!(
                "pierzu: warning: cannot delete the temporary folder {path} ({left} files were left): {error}"
            );
        }
    }
}

/// What cannot be listed is left to `remove_dir_all`. Links are files here: never followed.
fn add_files(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_folder {
            add_files(&entry.path(), files);
        } else {
            files.push(entry.path());
        }
    }
}

#[cfg(unix)]
fn create_private(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

/// The temporary folder of a Windows user is private already.
#[cfg(not(unix))]
fn create_private(path: &Path) -> Result<(), Error> {
    std::fs::create_dir(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_new_and_is_deleted_with_its_files() {
        let one = TemporaryFolder::new().unwrap();
        let other = TemporaryFolder::new().unwrap();
        assert_ne!(one.path(), other.path());
        std::fs::write(one.path().join("file"), "text").unwrap();
        std::fs::create_dir_all(one.path().join("a/b")).unwrap();
        std::fs::write(one.path().join("a/b/deep"), "text").unwrap();
        let path = one.path().to_path_buf();
        drop(one);
        assert!(!path.exists());
        assert!(other.path().is_dir());
    }
}
