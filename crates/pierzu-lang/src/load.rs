use crate::limits::count_non_blank_lines;
use crate::{
    DiscoverError, Limit, Limits, ParseError, ParseSettings, PathPatterns, SourceFile,
    discover_ignoring,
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
    let discovery = discover_ignoring(root, ignored)?;
    let (files, not_loaded): (Vec<_>, Vec<_>) = discovery
        .files
        .par_iter()
        .filter_map(|source| {
            analyze(source, settings)
                .map_err(|error| not_loaded(source, error, &settings.limits))
                .transpose()
        })
        .partition_map(|result| match result {
            Ok(file) => Either::Left(file),
            Err(not_loaded) => Either::Right(not_loaded),
        });
    let mut loaded = Loaded {
        files,
        unread_lines: discovery.errors.len(),
        root_in_project: discovery.root_in_project,
        ignored: discovery.ignored,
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
        .extend(discovery.errors.iter().map(ToString::to_string));
    Ok(loaded)
}

fn not_loaded(source: &SourceFile, error: ParseError, limits: &Limits) -> (NotLoaded, usize) {
    match error {
        ParseError::OverLimit { limit, .. } => {
            let lines = count_non_blank_lines(&source.path).map_or(1, |lines| lines.max(1));
            let file = source.repo_path.clone();
            let over_limit = OverLimit { file, limit, lines };
            (NotLoaded::OverLimit(over_limit), lines)
        }
        error => (
            NotLoaded::Error(error.to_string()),
            unread_lines(source, limits),
        ),
    }
}

/// Without a tree the comments are not known, so they count as code: more lines not measured, not fewer.
fn unread_lines(source: &SourceFile, limits: &Limits) -> usize {
    match source.read(limits) {
        Ok(Some(text)) => text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
            .max(1),
        Ok(None) => 0,
        Err(_) => 1,
    }
}

fn analyze(
    source: &SourceFile,
    settings: &ParseSettings,
) -> Result<Option<AnalyzedFile>, ParseError> {
    let Some(parsed) = source.parse(settings)? else {
        return Ok(None);
    };
    Ok(Some(
        source.language.analyze(source.repo_path.clone(), parsed),
    ))
}
