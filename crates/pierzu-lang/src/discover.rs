use crate::{Language, ParseError, language_for_path, parse_source, project_root, read_source};
use ignore::{DirEntry, WalkBuilder};
use pierzu_core::ParsedFile;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A file Pierzu will analyze, found under the analyzed root.
#[derive(Debug)]
pub struct SourceFile {
    pub path: PathBuf,
    /// Path from the analyzed root with `/` separators on every OS; this is what reports show.
    pub relative: String,
    pub language: &'static dyn Language,
    pub project_root: Arc<Path>,
}

impl SourceFile {
    /// The file's text, or `None` when it is generated (see [`is_generated`]): generated files are never analyzed.
    pub fn read(&self) -> Result<Option<String>, ParseError> {
        let source = read_source(&self.path)?;
        Ok((!is_generated(&source)).then_some(source))
    }

    /// `None` when the file is generated.
    pub fn parse(&self) -> Result<Option<ParsedFile>, ParseError> {
        let Some(source) = self.read()? else {
            return Ok(None);
        };
        let file = parse_source(self.language, PathBuf::from(&self.relative), source)?;
        let name_path = self.language.name_path(&self.path, &self.project_root);
        Ok(Some(file.with_name_path(name_path)))
    }
}

/// What a walk found. Errors (unreadable directories, bad ignore files) don't stop the walk; the caller decides
/// how to report them.
#[derive(Debug, Default)]
pub struct Discovery {
    /// Sorted by `relative`, so output does not depend on the file system's listing order.
    pub files: Vec<SourceFile>,
    pub errors: Vec<ignore::Error>,
}

/// Finds the source files of every supported language under `root`.
///
/// Follows the `.gitignore` and `.ignore` files in the tree (also outside a git repository) but not the user's
/// global excludes or `.git/info/exclude`, so every machine finds the same files. Skips hidden files and
/// directories, symbolic links, and build output: `target/` at the root and any directory tagged with a valid
/// `CACHEDIR.TAG` (Cargo tags every target directory, whatever its name). Files whose content says they are
/// generated are skipped when read: see [`SourceFile::read`]. `root` may also be a single file.
pub fn discover(root: &Path) -> Discovery {
    let walk = WalkBuilder::new(root)
        .require_git(false)
        .git_global(false)
        .git_exclude(false)
        .filter_entry(|entry| !is_build_output(entry))
        .build();
    let project_root: Arc<Path> = project_root(root).into();
    let mut discovery = Discovery::default();
    for entry in walk {
        match entry {
            Ok(entry) => discovery
                .files
                .extend(source_file(root, &project_root, entry)),
            Err(error) => discovery.errors.push(error),
        }
    }
    // One sort over full paths: the walker's per-directory sorting would put `a/mod.rs` before `a.rs`.
    // Lossy names can collide; the real path breaks the tie so the order stays stable.
    discovery.files.sort_unstable_by(|a, b| {
        a.relative
            .cmp(&b.relative)
            .then_with(|| a.path.cmp(&b.path))
    });
    discovery
}

fn is_build_output(entry: &DirEntry) -> bool {
    let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
    is_dir && ((entry.depth() == 1 && entry.file_name() == "target") || has_cache_tag(entry.path()))
}

/// A directory is tagged when its `CACHEDIR.TAG` starts with the signature of the Cache Directory Tagging spec.
fn has_cache_tag(dir: &Path) -> bool {
    const SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55";
    let mut start = [0; SIGNATURE.len()];
    File::open(dir.join("CACHEDIR.TAG"))
        .and_then(|mut tag| tag.read_exact(&mut start))
        .is_ok_and(|()| start == SIGNATURE)
}

fn source_file(root: &Path, project_root: &Arc<Path>, entry: DirEntry) -> Option<SourceFile> {
    if !entry.file_type().is_some_and(|kind| kind.is_file()) {
        return None;
    }
    let language = language_for_path(entry.path())?;
    let relative = relative_path(root, entry.path())?;
    Some(SourceFile {
        path: entry.into_path(),
        relative,
        language,
        project_root: Arc::clone(project_root),
    })
}

/// `path` relative to `root`, joined with `/`; the file name when `root` is the file itself. Names that aren't
/// valid Unicode are converted lossily.
fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = match path.strip_prefix(root).ok()? {
        same if same.as_os_str().is_empty() => Path::new(path.file_name()?),
        relative => relative,
    };
    let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
    Some(parts.join("/"))
}

/// True when the file says it is generated: `@generated` in its first 5 lines (the convention of Cargo,
/// protobuf, Bazel and most code generators). Generated files are never analyzed.
pub fn is_generated(source: &str) -> bool {
    source
        .lines()
        .take(5)
        .any(|line| line.contains("@generated"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_marker_counts_only_in_the_first_five_lines() {
        assert!(is_generated("// @generated by protoc\nfn a() {}"));
        assert!(is_generated("\n\n\n\n/* @generated */\n"));
        assert!(!is_generated("\n\n\n\n\n// @generated\n"));
        assert!(!is_generated("fn generated() {}\n"));
    }

    #[test]
    fn relative_paths_use_forward_slashes() {
        let root = Path::new("project");
        let path = root.join("src").join("a").join("b.rs");
        assert_eq!(relative_path(root, &path).as_deref(), Some("src/a/b.rs"));
        assert_eq!(relative_path(root, Path::new("elsewhere/b.rs")), None);
        let file = Path::new("project/src/main.rs");
        assert_eq!(relative_path(file, file).as_deref(), Some("main.rs"));
    }
}
