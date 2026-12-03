//! C++ export macros that Pierzu finds by itself and reads like the names in `ignored_macros`.

use crate::cpp::{MacroDefinitions, add_definition};
use crate::{
    IgnoredMacros, Language, ParseError, PathPatterns, ReadFiles, SourceFile, discover_ignoring,
};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};

/// Names that C++ reads as keywords in some places: a project that defines one as nothing does it for old compilers, not
/// to mark an export.
const CONTEXTUAL_KEYWORDS: &[&str] = &["final", "import", "module", "override"];

/// What the C++ files of a project say about its macros.
#[derive(Debug, Default, Clone)]
pub struct ProjectMacros {
    /// Each name that a `#define` of the project defines, and whether every one of its definitions is an export mark.
    only_export_marks: BTreeMap<String, bool>,
    /// The names in the code of the C++ files under the analyzed root that are not generated.
    used_in_code: HashSet<String>,
    /// A file or folder could not be read, so another definition can be missing.
    is_incomplete: bool,
}

impl ProjectMacros {
    /// Reads the `#define` lines of every C++ file of the project of `files`, and the code of `files`.
    pub(crate) fn of(files: &ReadFiles, ignored: &PathPatterns) -> Self {
        let incomplete = Self {
            is_incomplete: true,
            ..Self::default()
        };
        if !files.discovery_errors.is_empty() {
            return incomplete;
        }
        let others = match files.root_in_project.as_os_str().is_empty() {
            true => Some(Vec::new()),
            false => others_of_the_project(files.cpp_files(), ignored),
        };
        let Some(others) = others else {
            return incomplete;
        };
        let limits = files.limits;
        let of_others = others
            .into_par_iter()
            .map(|file| {
                let text = file.read_text(&limits).text;
                Self::of_file(text.as_deref(), false)
            })
            .reduce(Self::default, Self::merged);
        of_others.merged(files.macros_of_files.clone())
    }

    /// The `#define` lines of one file, and the names in its code when `reads_uses`.
    pub(crate) fn of_file(text: Result<&str, &ParseError>, reads_uses: bool) -> Self {
        let mut macros = Self::default();
        match text {
            Ok(source) => macros.add(MacroDefinitions::of(source, reads_uses)),
            // Like the analysis, which does not read it either.
            Err(ParseError::OverLimit { .. }) => {}
            Err(_) => macros.is_incomplete = true,
        }
        macros
    }

    fn add(&mut self, file: MacroDefinitions) {
        for (name, is_mark) in file.only_export_marks {
            add_definition(&mut self.only_export_marks, name, is_mark);
        }
        self.used_in_code.extend(file.used_in_code);
    }

    pub(crate) fn merged(mut self, other: Self) -> Self {
        for (name, is_mark) in other.only_export_marks {
            add_definition(&mut self.only_export_marks, name, is_mark);
        }
        self.used_in_code.extend(other.used_in_code);
        self.is_incomplete |= other.is_incomplete;
        self
    }

    /// In name order, the object-like macros that every `#define` of the project defines as nothing, `__declspec(...)`,
    /// `__attribute__((...))`, `[[...]]` or calling conventions, and that the analyzed code here or in one of
    /// `also_used_in` uses, without the names of `configured`.
    pub fn export_macros(
        &self,
        also_used_in: &[&ProjectMacros],
        configured: &IgnoredMacros,
    ) -> Vec<String> {
        let is_used = |name: &str| {
            let mut sides = std::iter::once(self).chain(also_used_in.iter().copied());
            sides.any(|side| side.used_in_code.contains(name))
        };
        self.only_export_marks
            .iter()
            .filter(|&(name, &is_mark)| {
                is_mark
                    && !self.is_incomplete
                    && IgnoredMacros::is_macro_name(name)
                    && !CONTEXTUAL_KEYWORDS.contains(&name.as_str())
                    && !configured.contains(name)
                    && is_used(name)
            })
            .map(|(name, _)| name.clone())
            .collect()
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
        .filter(|file| is_cpp(file) && !known.contains(file.repo_path.as_str()));
    Some(others.collect())
}

pub(crate) fn is_cpp(file: &SourceFile) -> bool {
    file.language.name() == crate::Cpp.name()
}
