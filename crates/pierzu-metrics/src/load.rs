use pierzu_core::{AnalyzedFile, RepoPath};
use pierzu_lang::{SourceFile, discover};
use rayon::iter::Either;
use rayon::prelude::*;
use std::path::Path;

/// The files under a root, parsed and split into units, ready for [`pierzu_core::run_metrics`].
#[derive(Debug, Default)]
pub struct Loaded {
    /// In discovery order (sorted by path).
    pub files: Vec<AnalyzedFile>,
    /// Files or folders that could not be read, one message each; the rest is still analyzed.
    pub errors: Vec<String>,
}

/// Discovers, reads and parses every supported file under `root` (in parallel). Generated files are left out.
pub fn load(root: &Path) -> Loaded {
    let discovery = discover(root);
    let (files, mut errors): (Vec<_>, Vec<_>) = discovery
        .files
        .par_iter()
        .filter_map(|source| analyze(source).transpose())
        .partition_map(|result| match result {
            Ok(file) => Either::Left(file),
            Err(error) => Either::Right(error),
        });
    errors.extend(discovery.errors.iter().map(ToString::to_string));
    Loaded { files, errors }
}

fn analyze(source: &SourceFile) -> Result<Option<AnalyzedFile>, String> {
    let Some(parsed) = source.parse().map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let path = RepoPath::new(&source.relative)
        .map_err(|error| format!("{}: {error}", source.path.display()))?;
    let units = source.language.extract_units(&parsed);
    Ok(Some(AnalyzedFile::new(path, parsed, units)))
}
