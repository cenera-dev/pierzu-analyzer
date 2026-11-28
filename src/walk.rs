use crate::syntax::Language;
use ignore::WalkBuilder;
use std::path::{Path, PathBuf};

pub fn find_source_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for entry in WalkBuilder::new(root).build() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(err) => {
                eprintln!("warning {err}");
                continue;
            }
        };

        let path = entry.path();
        if path.is_file() && is_source_file(path) {
            files.push(path.to_path_buf());
        }
    }
    files.sort();
    files
}

/// A file the analyzer has a language for; the extension list lives only in `Language::from_path`.
fn is_source_file(path: &Path) -> bool {
    Language::from_path(path).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_c_sources_headers_and_rust() {
        assert!(is_source_file(Path::new("foo.c")));
        assert!(is_source_file(Path::new("foo.h")));
        assert!(is_source_file(Path::new("main.rs")));
    }

    #[test]
    fn ignores_txt_files() {
        assert!(!is_source_file(Path::new("foo.txt")));
    }

    #[test]
    fn ignores_files_without_extension() {
        assert!(!is_source_file(Path::new("Makefile")));
    }

    #[test]
    fn walks_a_folder_with_c_and_rust() {
        let files = find_source_files(Path::new("samples"));
        assert!(files.iter().any(|f| f.ends_with("hello.rs")));
        assert!(files.iter().any(|f| f.ends_with("smelly.c")));
    }
}
