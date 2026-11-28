use crate::Pattern;
use crate::paths::file_name_only;
use crate::{Cpp, Rust, Syntax};
use pierzu_core::{ParsedFile, Unit, number_duplicate_names};
use std::ops::Range;
use std::path::{Path, PathBuf};

/// Everything Pierzu needs to know about one programming language. Code above this crate never looks at a
/// language's node kinds; it asks through this trait.
pub trait Language: Send + Sync + std::fmt::Debug {
    fn name(&self) -> &'static str;
    /// File extensions without the dot, lowercase; matched case-insensitively (`.CPP` is C++).
    fn extensions(&self) -> &'static [&'static str];
    fn grammar(&self) -> tree_sitter::Language;
    fn syntax(&self) -> &'static dyn Syntax;

    /// Doc comments are comments too; lines of code are counted around them.
    fn is_comment(&self, node: tree_sitter::Node) -> bool;

    /// Must not depend on the folder being analyzed; lookups stop at `project_root`. Default: the file name.
    fn name_path(&self, path: &Path, _project_root: &Path) -> PathBuf {
        file_name_only(path)
    }

    /// Default: the file name with its extension (`util.h`).
    fn file_unit_name(&self, file: &ParsedFile) -> String {
        file.name_path()
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The file's function units in source order, with qualified names (no `#N` suffixes yet).
    fn function_units(&self, file: &ParsedFile) -> Vec<Unit>;

    /// Ids of `ERROR` / `MISSING` nodes that are valid code the grammar can't express (C++: the Catch2
    /// `TEST_CASE(...) {}` form), recorded in the `ParsedFile` at parse time. Default: none.
    fn accepted_errors(&self, _file: &ParsedFile) -> Vec<usize> {
        Vec::new()
    }

    /// Byte ranges of the file's test code (spec §1.1), in source order; the whole file for a test file.
    fn test_ranges(&self, _file: &ParsedFile) -> Vec<Range<usize>> {
        Vec::new()
    }

    /// The query source (`queries/<language>/<rule>.scm`) describing `pattern` in this language; see
    /// [`crate::PatternQuery`] for its conventions, [`crate::pattern_query`] for the compiled query. Default: none.
    fn pattern_source(&self, _pattern: Pattern) -> Option<&'static str> {
        None
    }

    /// The file unit first, then the functions in source order, repeated names numbered and test code marked.
    fn extract_units(&self, file: &ParsedFile) -> Vec<Unit> {
        let mut units = vec![Unit::file(self.file_unit_name(file), file)];
        units.extend(self.function_units(file));
        number_duplicate_names(&mut units[1..]);
        let tests = self.test_ranges(file);
        for unit in &mut units {
            unit.is_test = tests
                .iter()
                .any(|test| test.start <= unit.bytes.start && unit.bytes.end <= test.end);
        }
        units
    }
}

/// Every supported language. The extension lists must not overlap.
pub static LANGUAGES: &[&dyn Language] = &[&Rust, &Cpp];

/// The language whose [`Language::name`] is `name` (what `ParsedFile::language` holds).
/// `None` for a name no language has.
pub fn language_named(name: &str) -> Option<&'static dyn Language> {
    LANGUAGES
        .iter()
        .copied()
        .find(|language| language.name() == name)
}

/// The language that handles `path`, chosen by its extension.
pub fn language_for_path(path: &Path) -> Option<&'static dyn Language> {
    let extension = path.extension()?.to_str()?;
    LANGUAGES.iter().copied().find(|language| {
        language
            .extensions()
            .iter()
            .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_for(path: &str) -> Option<&'static str> {
        language_for_path(Path::new(path)).map(|language| language.name())
    }

    #[test]
    fn picks_the_language_by_extension() {
        assert_eq!(name_for("src/main.rs"), Some("rust"));
        for path in [
            "a.cpp", "a.cc", "a.cxx", "a.c++", "a.hpp", "a.h", "a.inl", "a.ixx",
        ] {
            assert_eq!(name_for(path), Some("cpp"), "{path}");
        }
    }

    #[test]
    fn languages_are_found_by_their_unique_name() {
        for language in LANGUAGES {
            let found = language_named(language.name()).map(|found| found.name());
            assert_eq!(found, Some(language.name()));
        }
        assert!(language_named("cobol").is_none());
    }

    #[test]
    fn extensions_match_in_any_case() {
        assert_eq!(name_for("lib.RS"), Some("rust"));
        assert_eq!(name_for("A.CPP"), Some("cpp"));
        assert_eq!(name_for("a.H"), Some("cpp"));
    }

    #[test]
    fn other_files_have_no_language() {
        for path in ["README.md", "Makefile", "a.c", ".rs", "a.rs.bak"] {
            assert_eq!(name_for(path), None, "{path}");
        }
    }

    #[test]
    fn extension_lists_are_lowercase_and_do_not_overlap() {
        let mut all: Vec<&str> = LANGUAGES
            .iter()
            .flat_map(|l| l.extensions())
            .copied()
            .collect();
        for extension in &all {
            assert_eq!(*extension, extension.to_ascii_lowercase(), "{extension}");
        }
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
