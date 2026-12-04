//! The languages Pierzu supports, and what is chosen or compiled over all of them.

use crate::{CodeLines, Cpp, Language, Pattern, PatternQuery, Rust};
use pierzu_core::AnalyzedFile;
use std::path::Path;
use std::sync::OnceLock;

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

/// The query for `pattern` in `language` (one of [`LANGUAGES`]), compiled on first use. `None` when the language
/// doesn't describe the pattern (or its query is broken, which a test rules out).
pub fn pattern_query(language: &dyn Language, pattern: Pattern) -> Option<&'static PatternQuery> {
    static COMPILED: OnceLock<Vec<Vec<Option<PatternQuery>>>> = OnceLock::new();
    let all = COMPILED.get_or_init(|| {
        LANGUAGES
            .iter()
            .map(|language| {
                Pattern::ALL
                    .iter()
                    .map(|&pattern| {
                        let source = language.pattern_source(pattern)?;
                        PatternQuery::new(*language, source).ok()
                    })
                    .collect()
            })
            .collect()
    });
    let position = LANGUAGES
        .iter()
        .position(|known| known.name() == language.name())?;
    all[position][pattern.index()].as_ref()
}

/// The file's lines of code outside its test code: what file_length measures and what weighs a file in the project's
/// health score.
///
/// Every parsed file names one of [`LANGUAGES`]; a release build that breaks this counts 0 lines, so no file-length
/// finding.
pub fn production_lines_of_code(file: &AnalyzedFile) -> usize {
    let parsed = file.parsed();
    let language = language_named(parsed.language());
    debug_assert!(
        language.is_some(),
        "{} is not a supported language",
        parsed.language()
    );
    language.map_or(0, |language| {
        CodeLines::new(language, parsed).count(&file.production_code())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;
    use pierzu_core::RepoPath;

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

    #[test]
    fn production_lines_of_code_leaves_out_test_code() {
        let source = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
        let parsed = parse_source(&Rust, "a.rs".into(), source.to_owned()).unwrap();
        let file = Rust.analyze(RepoPath::new("a.rs").unwrap(), parsed);
        assert_eq!(production_lines_of_code(&file), 1);
    }
}
