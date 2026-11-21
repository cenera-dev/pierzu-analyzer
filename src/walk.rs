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
        if path.is_file() && is_c_file(path) {
            files.push(path.to_path_buf());
        }
    }
    files.sort();
    files
}

fn is_c_file(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("c" | "h")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_c_file_detects_headers_and_sources() {
        let path_header = Path::new("foo.h");
        let path_souce = Path::new("foo.c");

        assert!(is_c_file(path_header));
        assert!(is_c_file(path_souce));
    }

    #[test]
    fn is_c_file_detects_ignores_txt_files() {
        let txt_header = Path::new("foo.txt");
        assert!(!is_c_file(txt_header));
    }

    #[test]
    fn is_c_file_detects_ignores_make_files() {
        let make_header = Path::new("foo");
        assert!(!is_c_file(make_header));
    }
}
