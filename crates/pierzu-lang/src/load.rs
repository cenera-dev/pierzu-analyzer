use crate::{
    DiscoverError, ParseError, ParseSettings, PathPatterns, SourceFile, discover_ignoring,
};
use pierzu_core::AnalyzedFile;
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
    /// See [`crate::Discovery::root_in_project`].
    pub root_in_project: PathBuf,
    /// See [`crate::Discovery::ignored`].
    pub ignored: usize,
    /// The lines of the files in `errors`, which Pierzu could not measure: the non-blank lines of a file that it read
    /// but could not parse, and 1 for a file or folder that it could not read, so that the share is never 100%.
    pub unread_lines: usize,
    /// See [`crate::IgnoredMacros::found`].
    pub export_macros: Vec<String>,
}

/// Discovers, reads and parses every supported file under `root` (in parallel), without the paths `ignored` matches
/// (see [`discover_ignoring`]). Generated files are left out.
pub fn load(
    root: &Path,
    ignored: &PathPatterns,
    settings: &ParseSettings,
) -> Result<Loaded, DiscoverError> {
    let discovery = discover_ignoring(root, ignored)?;
    let (files, not_parsed): (Vec<_>, Vec<_>) = discovery
        .files
        .par_iter()
        .filter_map(|source| {
            analyze(source, settings)
                .map_err(|error| (error.to_string(), unread_lines(source)))
                .transpose()
        })
        .partition_map(|result| match result {
            Ok(file) => Either::Left(file),
            Err(not_parsed) => Either::Right(not_parsed),
        });
    let (mut errors, unread): (Vec<_>, Vec<_>) = not_parsed.into_iter().unzip();
    errors.extend(discovery.errors.iter().map(ToString::to_string));
    Ok(Loaded {
        files,
        unread_lines: unread.iter().sum::<usize>() + discovery.errors.len(),
        errors,
        root_in_project: discovery.root_in_project,
        ignored: discovery.ignored,
        export_macros: settings.ignored_macros.found().to_vec(),
    })
}

/// Without a tree the comments are not known, so they count as code: more lines not measured, not fewer.
fn unread_lines(source: &SourceFile) -> usize {
    match source.read() {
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
