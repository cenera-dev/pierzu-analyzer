use crate::{
    DiscoverError, ParseError, ParseSettings, PathPatterns, SourceFile, discover_ignoring,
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
    /// The files that could not be read or parsed (not the folders), sorted by path.
    pub unreadable: Vec<RepoPath>,
    /// See [`crate::Discovery::root_in_project`].
    pub root_in_project: PathBuf,
}

/// Discovers, reads and parses every supported file under `root` (in parallel), without the paths `ignored` matches
/// (see [`discover_ignoring`]). Generated files are left out.
pub fn load(
    root: &Path,
    ignored: &PathPatterns,
    settings: &ParseSettings,
) -> Result<Loaded, DiscoverError> {
    let discovery = discover_ignoring(root, ignored)?;
    let (files, failed): (Vec<_>, Vec<_>) = discovery
        .files
        .par_iter()
        .filter_map(|source| {
            let failed = |error: ParseError| (source.repo_path.clone(), error.to_string());
            analyze(source, settings).map_err(failed).transpose()
        })
        .partition_map(|result| match result {
            Ok(file) => Either::Left(file),
            Err(failure) => Either::Right(failure),
        });
    let (unreadable, mut errors): (Vec<RepoPath>, Vec<String>) = failed.into_iter().unzip();
    errors.extend(discovery.errors.iter().map(ToString::to_string));
    Ok(Loaded {
        files,
        errors,
        unreadable,
        root_in_project: discovery.root_in_project,
    })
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
