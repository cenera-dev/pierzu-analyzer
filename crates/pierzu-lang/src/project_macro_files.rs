//! Reads the C++ files of a project for its macros, within the limits of the analysis.

use crate::{ParseError, PathPatterns, ProjectMacros, ReadFiles, SourceFile, discover_ignoring};
use rayon::prelude::*;
use std::collections::HashSet;

impl ReadFiles {
    /// The macros of every C++ file of their project, and the names in their code. The other files of the project are
    /// found without what `ignored` matches.
    pub fn macros(&self, ignored: &PathPatterns) -> ProjectMacros {
        if !self.discovery_errors.is_empty() {
            return ProjectMacros::incomplete();
        }
        let others = match self.root_in_project.as_os_str().is_empty() {
            true => Some(Vec::new()),
            false => others_of_the_project(self.cpp_files(), ignored),
        };
        let Some(others) = others else {
            return ProjectMacros::incomplete();
        };
        let limits = self.limits;
        let of_others = others
            .into_par_iter()
            .map(|file| {
                let text = file.read_text(&limits).text;
                macros_of_file(text.as_deref(), false)
            })
            .reduce(ProjectMacros::default, ProjectMacros::merged);
        of_others.merged(self.macros_of_files.clone())
    }
}

/// The macros of one file, and the names in its code when `reads_uses`.
pub(crate) fn macros_of_file(text: Result<&str, &ParseError>, reads_uses: bool) -> ProjectMacros {
    match text {
        Ok(source) => ProjectMacros::of_source(source, reads_uses),
        // Like the analysis, which does not read it either.
        Err(ParseError::OverLimit { .. }) => ProjectMacros::default(),
        Err(_) => ProjectMacros::incomplete(),
    }
}

/// The C++ files of the project of the analyzed files that are not among them; `None` when a file or folder of the
/// project cannot be read.
fn others_of_the_project<'a>(
    analyzed: impl Iterator<Item = &'a SourceFile>,
    ignored: &PathPatterns,
) -> Option<Vec<SourceFile>> {
    let mut analyzed = analyzed.peekable();
    let Some(first) = analyzed.peek() else {
        return Some(Vec::new());
    };
    let project = discover_ignoring(&first.project_root, ignored).ok()?;
    if !project.errors.is_empty() {
        return None;
    }
    let known: HashSet<&str> = analyzed.map(|file| file.repo_path.as_str()).collect();
    let others = project
        .files
        .into_iter()
        .filter(|file| file.is_cpp() && !known.contains(file.repo_path.as_str()));
    Some(others.collect())
}
