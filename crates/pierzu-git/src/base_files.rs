//! The files of a commit in a temporary folder. Creating, reading and deleting a file is slow on some systems, so many
//! are handled at once.

use crate::TemporaryFolder;
use crate::command::GitError;
use rayon::prelude::*;
use sha1::{Digest, Sha1};
use std::collections::BTreeSet;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

/// Larger files are left to `cat-file`, so that a large file in the working tree is not read for nothing.
const LARGEST_FILE_READ: u64 = 1 << 20;

const SHA1_ID_LENGTH: usize = 40;

/// For each of `files` (path, content id), its content from the working tree under `root` when Git stores that content
/// with the same id: so it is the content of the commit, which `cat-file` need not read. The file is taken as it is, or
/// with CRLF as LF, as a checkout can write it.
pub(crate) fn in_working_tree(root: &Path, files: &[(&str, &str)]) -> Vec<Option<Vec<u8>>> {
    files
        .par_iter()
        .map(|&(path, id)| content_with_id(&root.join(path), id))
        .collect()
}

fn content_with_id(path: &Path, id: &str) -> Option<Vec<u8>> {
    if id.len() != SHA1_ID_LENGTH {
        return None;
    }
    // Opening a pipe or a device can wait for ever.
    if !std::fs::symlink_metadata(path).is_ok_and(|about| about.is_file()) {
        return None;
    }
    let mut content = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    let read = file.take(LARGEST_FILE_READ + 1).read_to_end(&mut content);
    if read.ok().and_then(|length| u64::try_from(length).ok())? > LARGEST_FILE_READ {
        return None;
    }
    if blob_id(&content) == id {
        return Some(content);
    }
    let with_lf = crlf_as_lf(&content)?;
    (blob_id(&with_lf) == id).then_some(with_lf)
}

/// The id that Git gives to `content` in a repository of SHA-1 ids.
fn blob_id(content: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", content.len()));
    hasher.update(content);
    let mut id = String::with_capacity(SHA1_ID_LENGTH);
    for byte in hasher.finalize().iter() {
        id.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        id.push(char::from(HEX_DIGITS[usize::from(byte & 0xf)]));
    }
    id
}

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

fn crlf_as_lf(content: &[u8]) -> Option<Vec<u8>> {
    if !content.contains(&b'\r') {
        return None;
    }
    let mut with_lf = Vec::with_capacity(content.len());
    let mut bytes = content.iter().peekable();
    while let Some(&byte) = bytes.next() {
        if byte != b'\r' || bytes.peek() != Some(&&b'\n') {
            with_lf.push(byte);
        }
    }
    (with_lf.len() < content.len()).then_some(with_lf)
}

/// `contents` (path, content) in a new temporary folder. When writing them at once fails, they are written again one by
/// one in another new folder, so that the error is always that of the first file, in their order, that cannot be written.
pub(crate) fn written(contents: &[(&str, &[u8])]) -> Result<TemporaryFolder, GitError> {
    let folder = TemporaryFolder::new().map_err(GitError::TemporaryFiles)?;
    if write_at_once(folder.path(), contents).is_ok() {
        return Ok(folder);
    }
    drop(folder);
    let folder = TemporaryFolder::new().map_err(GitError::TemporaryFiles)?;
    let mut folders = BTreeSet::new();
    for &(path, content) in contents {
        write_new(folder.path(), path, content, &mut folders).map_err(|error| {
            match error.kind() {
                ErrorKind::AlreadyExists => GitError::Path(path.to_owned()),
                _ => GitError::TemporaryFiles(error),
            }
        })?;
    }
    Ok(folder)
}

fn write_at_once(root: &Path, contents: &[(&str, &[u8])]) -> std::io::Result<()> {
    let mut folders = BTreeSet::new();
    for (path, _) in contents {
        create_folders(root, path, &mut folders)?;
    }
    contents
        .par_iter()
        .try_for_each(|(path, content)| write_file(root, path, content))
}

/// A file or a folder that exists and was not made for exactly this name is an error: two names that differ only in
/// case are one on some systems.
fn write_new<'path>(
    root: &Path,
    path: &'path str,
    content: &[u8],
    folders: &mut BTreeSet<&'path str>,
) -> std::io::Result<()> {
    create_folders(root, path, folders)?;
    write_file(root, path, content)
}

fn write_file(root: &Path, path: &str, content: &[u8]) -> std::io::Result<()> {
    std::fs::File::create_new(root.join(path))?.write_all(content)
}

fn create_folders<'path>(
    root: &Path,
    path: &'path str,
    folders: &mut BTreeSet<&'path str>,
) -> std::io::Result<()> {
    for (end, _) in path.match_indices('/') {
        let (folder, _) = path.split_at(end);
        if folders.insert(folder) {
            std::fs::create_dir(root.join(folder))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_never_written_over_another() {
        let folder = TemporaryFolder::new().unwrap();
        let folders = &mut BTreeSet::new();
        let mut write = |path, text| write_new(folder.path(), path, text, folders);
        write("in/a.rs", b"one").unwrap();
        write("in/deep/b.rs", b"b").unwrap();
        assert!(write("in/a.rs", b"two").is_err());
        let text = std::fs::read(folder.path().join("in/a.rs")).unwrap();
        assert_eq!(text, b"one");
        let is_one_folder = folder.path().join("IN").exists();
        assert_eq!(write("IN/c.rs", b"c").is_err(), is_one_folder);
    }

    fn many_files() -> Vec<(String, Vec<u8>)> {
        (0..300)
            .map(|number| {
                let path = format!("f{}/d{}/file{number}.rs", number % 7, number % 3);
                (
                    path,
                    format!("fn f{number}() {{}}\n")
                        .repeat(number % 5)
                        .into_bytes(),
                )
            })
            .collect()
    }

    fn as_contents(files: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> {
        files
            .iter()
            .map(|(path, content)| (path.as_str(), content.as_slice()))
            .collect()
    }

    #[test]
    fn every_file_is_written_with_its_content_and_deleted_with_the_folder() {
        let files = many_files();
        let folder = written(&as_contents(&files)).unwrap();
        for (path, content) in &files {
            assert_eq!(
                &std::fs::read(folder.path().join(path)).unwrap(),
                content,
                "{path}"
            );
        }
        let path = folder.path().to_path_buf();
        drop(folder);
        assert!(!path.exists());
    }

    fn names_differ_only_by_case_are_one() -> bool {
        let folder = TemporaryFolder::new().unwrap();
        std::fs::write(folder.path().join("x"), "").unwrap();
        folder.path().join("X").exists()
    }

    /// The two names are far apart, so that two threads write them.
    #[test]
    fn the_error_is_that_of_the_first_file_that_cannot_be_written_in_their_order() {
        let mut files = many_files();
        files.insert(0, ("same/A.rs".to_owned(), b"first".to_vec()));
        files.push(("same/a.rs".to_owned(), b"second".to_vec()));
        files.push(("same/A.rs".to_owned(), b"third".to_vec()));
        let expected = if names_differ_only_by_case_are_one() {
            "same/a.rs"
        } else {
            "same/A.rs"
        };
        for _ in 0..10 {
            let error = written(&as_contents(&files)).unwrap_err();
            assert!(
                matches!(&error, GitError::Path(path) if path == expected),
                "{error:?}"
            );
        }
    }

    #[test]
    fn the_working_tree_gives_only_the_content_that_git_stores() {
        let folder = TemporaryFolder::new().unwrap();
        let write = |path: &str, content: &[u8]| {
            std::fs::write(folder.path().join(path), content).unwrap();
        };
        let stored: &[u8] = b"fn a() {}\n";
        write("same.rs", stored);
        write("crlf.rs", b"fn a() {}\r\n");
        write("changed.rs", b"fn b() {}\n");
        write("lone_cr.rs", b"fn a() {}\r");
        std::fs::create_dir(folder.path().join("folder.rs")).unwrap();
        // printf 'fn a() {}\n' | git hash-object --stdin
        let id = "ca05282d78fc4edbdc73e5ec2ce1fe1e16725e42";
        assert_eq!(blob_id(stored), id);
        let paths = [
            "same.rs",
            "crlf.rs",
            "changed.rs",
            "lone_cr.rs",
            "folder.rs",
            "missing.rs",
        ];
        let files: Vec<(&str, &str)> = paths.iter().map(|path| (*path, id)).collect();
        let found = in_working_tree(folder.path(), &files);
        let found: Vec<Option<&[u8]>> = found.iter().map(Option::as_deref).collect();
        assert_eq!(found, [Some(stored), Some(stored), None, None, None, None]);
    }

    #[test]
    fn a_large_file_and_an_id_that_is_not_sha1_are_left_to_git() {
        let folder = TemporaryFolder::new().unwrap();
        let large = vec![b'x'; usize::try_from(LARGEST_FILE_READ).unwrap() + 1];
        std::fs::write(folder.path().join("large.rs"), &large).unwrap();
        std::fs::write(folder.path().join("small.rs"), "x").unwrap();
        let sha256 = "0".repeat(64);
        let (large_id, small_id) = (blob_id(&large), blob_id(b"x"));
        let files = [
            ("large.rs", large_id.as_str()),
            ("small.rs", sha256.as_str()),
            ("small.rs", small_id.as_str()),
        ];
        let found = in_working_tree(folder.path(), &files);
        assert_eq!(found, [None, None, Some(b"x".to_vec())]);
    }
}
