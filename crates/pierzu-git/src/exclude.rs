//! Which changed files the diff-size metric leaves out.

use crate::{ChangedFile, FileType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusion {
    /// In any directory.
    CargoLock,
    /// Its "lines" are a commit ID, not code in this repository.
    Submodule,
    Binary,
    /// Under `fixtures/` at the repository root.
    Fixture,
    /// Under `target/` at the repository root.
    BuildOutput,
    Generated,
}

/// Why `file` is left out of the diff size, or `None` when it counts.
///
/// `is_generated` is asked only when the path doesn't already decide, because answering usually means reading
/// the file ([`Repo::read_file`](crate::Repo::read_file) at `HEAD`, or at the merge-base for a deleted file)
/// and checking it with `pierzu_lang::is_generated`. The caller's answer must also cover the other files
/// analysis skips as generated (`ignore` paths in `pierzu.toml`), which this crate doesn't know. For a rename,
/// the new path decides.
pub fn exclusion(
    file: &ChangedFile,
    is_generated: impl FnOnce(&ChangedFile) -> bool,
) -> Option<Exclusion> {
    let path = file.path.as_str();
    if path.rsplit('/').next() == Some("Cargo.lock") {
        Some(Exclusion::CargoLock)
    } else if file.file_type == FileType::Submodule {
        Some(Exclusion::Submodule)
    } else if file.is_binary() {
        Some(Exclusion::Binary)
    } else if path.starts_with("fixtures/") {
        Some(Exclusion::Fixture)
    } else if path.starts_with("target/") {
        Some(Exclusion::BuildOutput)
    } else if is_generated(file) {
        Some(Exclusion::Generated)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChangeKind, LineCounts};

    fn text(path: &str) -> ChangedFile {
        ChangedFile {
            path: path.to_owned(),
            kind: ChangeKind::Modified,
            file_type: FileType::Regular,
            lines: Some(LineCounts {
                added: 1,
                deleted: 1,
            }),
        }
    }

    fn not_generated(_: &ChangedFile) -> bool {
        false
    }

    #[test]
    fn excludes_by_path() {
        let cases = [
            ("Cargo.lock", Some(Exclusion::CargoLock)),
            ("crates/a/Cargo.lock", Some(Exclusion::CargoLock)),
            ("fixtures/CX-01/a.rs", Some(Exclusion::Fixture)),
            ("target/debug/build.rs", Some(Exclusion::BuildOutput)),
            ("src/lib.rs", None),
            ("src/fixtures/a.rs", None),
            ("src/target/a.rs", None),
            ("NotCargo.lock", None),
            ("fixtures.rs", None),
        ];
        for (path, expected) in cases {
            assert_eq!(exclusion(&text(path), not_generated), expected, "{path}");
        }
    }

    #[test]
    fn excludes_binary_files() {
        let binary = ChangedFile {
            lines: None,
            ..text("logo.png")
        };
        assert_eq!(exclusion(&binary, not_generated), Some(Exclusion::Binary));
    }

    #[test]
    fn excludes_submodules() {
        let submodule = ChangedFile {
            file_type: FileType::Submodule,
            ..text("vendor/lib")
        };
        assert_eq!(
            exclusion(&submodule, |_| panic!("must not be asked")),
            Some(Exclusion::Submodule)
        );
    }

    #[test]
    fn asks_about_generated_content_only_when_the_path_does_not_decide() {
        assert_eq!(
            exclusion(&text("src/gen.rs"), |_| true),
            Some(Exclusion::Generated)
        );
        assert_eq!(
            exclusion(&text("Cargo.lock"), |_| panic!("must not be asked")),
            Some(Exclusion::CargoLock)
        );
    }
}
