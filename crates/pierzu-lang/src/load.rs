use crate::export_macros::is_cpp;
use crate::limits::{count_non_blank_lines, non_blank_lines};
use crate::{
    DiscoverError, IgnoredMacros, Limit, Limits, ParseError, ParseSettings, PathPatterns,
    ProjectMacros, SourceFile, discover_ignoring,
};
use pierzu_core::{AnalyzedFile, RepoPath};
use rayon::iter::Either;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

/// The files under a root, parsed and split into units, ready for [`pierzu_core::run_metrics`].
#[derive(Debug, Default)]
pub struct Loaded {
    /// In discovery order (sorted by path).
    pub files: Vec<AnalyzedFile>,
    /// Files or folders below the root that could not be read, one message each; the rest is still analyzed.
    pub errors: Vec<String>,
    /// Files that are not analyzed because they are over a safety limit, in discovery order.
    pub over_limit: Vec<OverLimit>,
    /// See [`crate::Discovery::root_in_project`].
    pub root_in_project: PathBuf,
    /// See [`crate::Discovery::ignored`].
    pub ignored: usize,
    /// The lines of the files in `errors` and `over_limit`, which Pierzu could not measure: the non-blank lines of a
    /// file that it read but could not parse or that is over a limit, and 1 for a file or folder that it could not read,
    /// so that the share is never 100%.
    pub unread_lines: usize,
    /// See [`crate::IgnoredMacros::found`].
    pub export_macros: Vec<String>,
}

impl Loaded {
    /// One message for each file or folder that is not analyzed, the files over a limit first.
    pub fn skipped(&self) -> Vec<String> {
        let over_limit = self.over_limit.iter();
        over_limit
            .map(|file| file.told("not analyzed"))
            .chain(self.errors.iter().cloned())
            .collect()
    }

    /// Takes the files over a limit that `is_left_out` accepts out of the files and lines that were not measured.
    pub fn leave_out_over_limit(
        &mut self,
        is_left_out: impl Fn(&OverLimit) -> bool,
    ) -> Vec<OverLimit> {
        let (left_out, kept): (Vec<OverLimit>, Vec<OverLimit>) =
            std::mem::take(&mut self.over_limit)
                .into_iter()
                .partition(is_left_out);
        self.over_limit = kept;
        self.unread_lines -= left_out.iter().map(|file| file.lines).sum::<usize>();
        left_out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverLimit {
    pub file: RepoPath,
    pub limit: Limit,
    /// Its part of [`Loaded::unread_lines`].
    pub lines: usize,
}

impl OverLimit {
    /// `src/big.cpp: larger than 10 MB, not analyzed`, with `outcome` at the end.
    pub fn told(&self, outcome: &str) -> String {
        format!("{}: {}, {outcome}", self.file.as_str(), self.limit)
    }
}

enum NotLoaded {
    OverLimit(OverLimit),
    Error(String),
}

/// Discovers, reads and parses every supported file under `root` (in parallel), without the paths `ignored` matches
/// (see [`discover_ignoring`]). Generated files are left out.
pub fn load(
    root: &Path,
    ignored: &PathPatterns,
    settings: &ParseSettings,
) -> Result<Loaded, DiscoverError> {
    let files = read_files(root, ignored, settings.limits)?;
    Ok(files.parse(settings.ignored_macros.clone()))
}

/// [`load`] with the export macros of the project of `root` read like the names in `ignored_macros`: see
/// [`ProjectMacros`].
pub fn load_project(
    root: &Path,
    ignored: &PathPatterns,
    settings: &ParseSettings,
) -> Result<Loaded, DiscoverError> {
    let files = read_files(root, ignored, settings.limits)?;
    let ignored_macros = settings.ignored_macros_with_exports_of(&files.macros(ignored), &[]);
    Ok(files.parse(ignored_macros))
}

/// The supported files under a root, read but not parsed yet, so that the `#define` lines of all of them can choose how
/// each is parsed without a second read.
#[derive(Debug)]
pub struct ReadFiles {
    /// In discovery order (sorted by path).
    files: Vec<ReadFile>,
    /// Of the C++ files among `files`, also the generated ones.
    pub(crate) macros_of_files: ProjectMacros,
    pub(crate) discovery_errors: Vec<ignore::Error>,
    pub(crate) root_in_project: PathBuf,
    /// How many files and folders the `ignored` patterns skipped.
    ignored_count: usize,
    pub(crate) limits: Limits,
}

#[derive(Debug)]
struct ReadFile {
    source: SourceFile,
    /// `None` when the file is generated.
    text: Result<Option<String>, ParseError>,
}

/// Discovers and reads every supported file under `root` (in parallel), without the paths `ignored` matches (see
/// [`discover_ignoring`]); a file over the size limit of `limits` is not read.
pub fn read_files(
    root: &Path,
    ignored: &PathPatterns,
    limits: Limits,
) -> Result<ReadFiles, DiscoverError> {
    let discovery = discover_ignoring(root, ignored)?;
    let (files, macros): (Vec<ReadFile>, Vec<ProjectMacros>) = discovery
        .files
        .into_par_iter()
        .map(|source| {
            let read = source.read_text(&limits);
            let macros = match is_cpp(&source) {
                true => ProjectMacros::of_file(read.text.as_deref(), !read.is_generated),
                false => ProjectMacros::default(),
            };
            let text = read.analyzed();
            (ReadFile { source, text }, macros)
        })
        .unzip();
    Ok(ReadFiles {
        files,
        macros_of_files: macros
            .into_par_iter()
            .reduce(ProjectMacros::default, ProjectMacros::merged),
        discovery_errors: discovery.errors,
        root_in_project: discovery.root_in_project,
        ignored_count: discovery.ignored,
        limits,
    })
}

impl ReadFiles {
    /// The other files of the project are found without what `ignored` matches.
    pub fn macros(&self, ignored: &PathPatterns) -> ProjectMacros {
        ProjectMacros::of(self, ignored)
    }

    /// The C++ files among them.
    pub(crate) fn cpp_files(&self) -> impl Iterator<Item = &SourceFile> {
        self.files
            .iter()
            .map(|file| &file.source)
            .filter(|file| is_cpp(file))
    }

    /// Parses the files that are not generated (in parallel), with the limits they were read with.
    pub fn parse(self, ignored_macros: IgnoredMacros) -> Loaded {
        let settings = ParseSettings {
            ignored_macros,
            limits: self.limits,
        };
        let (files, not_loaded): (Vec<_>, Vec<_>) = self
            .files
            .into_par_iter()
            .filter_map(|ReadFile { source, text }| {
                let lines_of_text = text
                    .as_ref()
                    .ok()
                    .and_then(Option::as_deref)
                    .map(non_blank_lines);
                analyze(&source, text, &settings)
                    .map_err(|error| not_loaded(&source, error, lines_of_text))
                    .transpose()
            })
            .partition_map(|result| match result {
                Ok(file) => Either::Left(file),
                Err(not_loaded) => Either::Right(not_loaded),
            });
        let mut loaded = Loaded {
            files,
            unread_lines: self.discovery_errors.len(),
            root_in_project: self.root_in_project,
            ignored: self.ignored_count,
            export_macros: settings.ignored_macros.found().to_vec(),
            ..Loaded::default()
        };
        for (not_loaded, lines) in not_loaded {
            loaded.unread_lines += lines;
            match not_loaded {
                NotLoaded::OverLimit(file) => loaded.over_limit.push(file),
                NotLoaded::Error(message) => loaded.errors.push(message),
            }
        }
        loaded
            .errors
            .extend(self.discovery_errors.iter().map(ToString::to_string));
        loaded
    }
}

/// Counts as not measured the lines of the text that was read, `lines_of_text`; those of the file when it was too large
/// to read; and 1 when it could not be read. Without a tree the comments are not known, so they count as code: more
/// lines not measured, not fewer.
fn not_loaded(
    source: &SourceFile,
    error: ParseError,
    lines_of_text: Option<usize>,
) -> (NotLoaded, usize) {
    match error {
        ParseError::OverLimit { limit, .. } => {
            let lines =
                at_least_one(lines_of_text.or_else(|| count_non_blank_lines(&source.path).ok()));
            let file = source.repo_path.clone();
            let over_limit = OverLimit { file, limit, lines };
            (NotLoaded::OverLimit(over_limit), lines)
        }
        error => (
            NotLoaded::Error(error.to_string()),
            at_least_one(lines_of_text),
        ),
    }
}

/// So that the share is never 100% when a file is not measured.
fn at_least_one(lines: Option<usize>) -> usize {
    lines.map_or(1, |lines| lines.max(1))
}

fn analyze(
    source: &SourceFile,
    text: Result<Option<String>, ParseError>,
    settings: &ParseSettings,
) -> Result<Option<AnalyzedFile>, ParseError> {
    let Some(text) = text? else {
        return Ok(None);
    };
    let parsed = source.parse_text(text, settings)?;
    Ok(Some(
        source.language.analyze(source.repo_path.clone(), parsed),
    ))
}
