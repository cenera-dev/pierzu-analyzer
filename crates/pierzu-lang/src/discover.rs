use crate::limits::read_start;
use crate::parse::{decode, read_source_shown_as};
use crate::paths::{Location, locate};
use crate::{
    Language, Limits, ParseError, ParseSettings, PathPatterns, language_for_path, parse_source_with,
};
use ignore::{DirEntry, Walk, WalkBuilder};
use pierzu_core::{ParsedFile, RepoPath};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A file Pierzu will analyze, found under the analyzed root.
#[derive(Debug)]
pub struct SourceFile {
    pub path: PathBuf,
    /// Relative to [`crate::project_root`] (the repository root), so it doesn't depend on the analyzed folder;
    /// this is what reports show.
    pub repo_path: RepoPath,
    pub language: &'static dyn Language,
    pub project_root: Arc<Path>,
}

impl SourceFile {
    pub(crate) fn is_cpp(&self) -> bool {
        self.language.name() == crate::Cpp.name()
    }

    /// The file's text, or `None` when it is generated (see [`is_generated`]): generated files are never analyzed.
    /// A file larger than the limit is not read, only its start, which tells whether it is generated; it is named by its
    /// `repo_path`.
    pub fn read(&self, limits: &Limits) -> Result<Option<String>, ParseError> {
        self.read_text(limits).analyzed()
    }

    /// [`Self::read`], with the text of a generated file kept.
    pub(crate) fn read_text(&self, limits: &Limits) -> SourceText {
        let shown = Path::new(self.repo_path.as_str());
        let text = read_source_shown_as(&self.path, shown, limits);
        let is_generated = match &text {
            Ok(source) => is_generated(source),
            Err(ParseError::OverLimit { .. }) => self.starts_as_generated(),
            Err(_) => false,
        };
        SourceText { text, is_generated }
    }

    fn starts_as_generated(&self) -> bool {
        const START: u64 = 1024 * 1024;
        read_start(&self.path, START).is_ok_and(|start| is_generated(&decode(start)))
    }

    /// `None` when the file is generated.
    pub fn parse(&self, settings: &ParseSettings) -> Result<Option<ParsedFile>, ParseError> {
        let Some(source) = self.read(&settings.limits)? else {
            return Ok(None);
        };
        self.parse_text(source, settings).map(Some)
    }

    pub(crate) fn parse_text(
        &self,
        source: String,
        settings: &ParseSettings,
    ) -> Result<ParsedFile, ParseError> {
        let file = parse_source_with(
            self.language,
            PathBuf::from(self.repo_path.as_str()),
            source,
            settings,
        )?;
        let name_path = self.language.name_path(&self.path, &self.project_root);
        Ok(file.with_name_path(name_path))
    }
}

/// What reading a file gave: its text or why there is none, and whether it is generated.
#[derive(Debug)]
pub(crate) struct SourceText {
    pub(crate) text: Result<String, ParseError>,
    pub(crate) is_generated: bool,
}

impl SourceText {
    /// The text to analyze: none for a generated file.
    pub(crate) fn analyzed(self) -> Result<Option<String>, ParseError> {
        match self.is_generated {
            true => Ok(None),
            false => self.text.map(Some),
        }
    }
}

/// What a walk found. Errors below the root (unreadable directories, bad ignore files) don't stop the walk; the
/// caller decides how to report them.
#[derive(Debug, Default)]
pub struct Discovery {
    /// Sorted by `repo_path`, so output does not depend on the file system's listing order.
    pub files: Vec<SourceFile>,
    pub errors: Vec<ignore::Error>,
    /// The analyzed root's path from the project root, which every `repo_path` starts with; empty when the
    /// root is the project root.
    pub root_in_project: PathBuf,
    /// How many files and folders the `ignored` patterns skipped (an ignored folder counts once).
    pub ignored: usize,
}

/// The analyzed root itself can't be walked, so nothing was found.
#[derive(Debug, thiserror::Error)]
pub enum DiscoverError {
    #[error("{}: {cause}", path.display())]
    Unreadable { path: PathBuf, cause: io::Error },
    #[error("{}: cannot resolve the path", path.display())]
    Unresolvable { path: PathBuf },
}

/// Finds the source files of every supported language under `root`.
///
/// Inside a git repository, follows git's rules only: the repository's `.gitignore` files (also those above
/// `root`), never `.ignore` files nor those of the folders around the repository. Outside one, follows the
/// `.gitignore` and `.ignore` files under `root` only. Never reads the user's global excludes or
/// `.git/info/exclude`, so every machine finds the same files. Skips hidden files and directories, symbolic links, and build output: `target/` at the
/// root and any directory tagged with a valid `CACHEDIR.TAG` (Cargo tags every target directory, whatever its
/// name). Files whose content says they are generated are skipped when read: see [`SourceFile::read`]. `root`
/// may also be a single file.
pub fn discover(root: &Path) -> Result<Discovery, DiscoverError> {
    discover_ignoring(root, &PathPatterns::default())
}

/// [`discover`] without the files and folders below `root` that `ignored` (relative to the project root)
/// matches; ignored folders are not walked. `root` itself is never ignored, even inside an ignored folder:
/// asking for a path by name analyzes it, as `git` and `ripgrep` do with explicit paths.
pub fn discover_ignoring(root: &Path, ignored: &PathPatterns) -> Result<Discovery, DiscoverError> {
    check_readable(root).map_err(|cause| DiscoverError::Unreadable {
        path: root.to_path_buf(),
        cause,
    })?;
    let location = locate(root).ok_or_else(|| DiscoverError::Unresolvable {
        path: root.to_path_buf(),
    })?;
    let skipped = Arc::new(AtomicUsize::new(0));
    let walk = walker(root, &location, ignored, Arc::clone(&skipped));
    let project_root: Arc<Path> = location.project_root.into();
    let source_file = |entry: DirEntry| -> Option<SourceFile> {
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            return None;
        }
        let language = language_for_path(entry.path())?;
        let below_root = entry.path().strip_prefix(root).ok()?;
        let repo_path = RepoPath::new(location.from_project_root.join(below_root)).ok()?;
        Some(SourceFile {
            path: entry.into_path(),
            repo_path,
            language,
            project_root: Arc::clone(&project_root),
        })
    };
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for entry in walk {
        match entry {
            Ok(entry) => files.extend(source_file(entry)),
            Err(error) => errors.push(error),
        }
    }
    // One sort over full paths: the walker's per-directory sorting would put `a/mod.rs` before `a.rs`.
    // Lossy names can collide; the real path breaks the tie so the order stays stable.
    files.sort_unstable_by(|a, b| {
        a.repo_path
            .cmp(&b.repo_path)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(Discovery {
        files,
        errors,
        root_in_project: location.from_project_root,
        ignored: skipped.load(Ordering::Relaxed),
    })
}

fn walker(
    root: &Path,
    location: &Location,
    ignored: &PathPatterns,
    skipped: Arc<AtomicUsize>,
) -> Walk {
    let is_ignored = ignore_filter(root, &location.from_project_root, ignored);
    let keeps = move |entry: &DirEntry| {
        if is_build_output(entry) {
            return false;
        }
        let skips = is_ignored(entry);
        let is_code = entry.file_type().is_some_and(|kind| kind.is_dir())
            || language_for_path(entry.path()).is_some();
        if skips && is_code {
            skipped.fetch_add(1, Ordering::Relaxed);
        }
        !skips
    };
    // A project outside a repository may sit in any folder (a tarball in a cache that ignores everything), so
    // the folders around it say nothing about its files.
    WalkBuilder::new(root)
        .require_git(location.in_repository)
        .parents(location.in_repository)
        .ignore(!location.in_repository)
        .git_global(false)
        .git_exclude(false)
        .filter_entry(keeps)
        .build()
}
/// Whether a walked entry below `root` is ignored; `from_project_root` turns its path into the patterns' base.
fn ignore_filter(
    root: &Path,
    from_project_root: &Path,
    ignored: &PathPatterns,
) -> impl Fn(&DirEntry) -> bool + Send + Sync + 'static {
    let (root, from_project_root, ignored) = (
        root.to_path_buf(),
        from_project_root.to_path_buf(),
        ignored.clone(),
    );
    move |entry: &DirEntry| {
        entry.depth() > 0
            && entry.path().strip_prefix(&root).is_ok_and(|below_root| {
                let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
                ignored.matches_entry(&from_project_root.join(below_root), is_dir)
            })
    }
}
fn check_readable(root: &Path) -> io::Result<()> {
    if std::fs::metadata(root)?.is_dir() {
        std::fs::read_dir(root)?;
    }
    Ok(())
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

/// True when the file says it is generated: `@generated` in its first 5 lines (the convention of Cargo,
/// protobuf, Bazel and most code generators). Generated files are never analyzed.
pub(crate) fn is_generated(source: &str) -> bool {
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
}
