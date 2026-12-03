use crate::ignore_comments::suppression_comments;
use crate::paths::file_name_only;
use crate::{Cpp, ParseSettings, Pattern, Rust, Syntax, TestWithoutAssertion};
use pierzu_core::{
    AnalyzedFile, Ctx, LintSuppression, ParsedFile, RepoPath, SkippedTest, TestAssertions, Unit,
    mark_test_units, number_duplicate_names,
};
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};

/// Everything Pierzu needs to know about one programming language. Code above this crate never looks at a
/// language's node kinds; it asks through this trait.
pub trait Language: Send + Sync + std::fmt::Debug {
    fn name(&self) -> &'static str;
    /// File extensions without the dot, lowercase; matched case-insensitively (`.CPP` is C++).
    fn extensions(&self) -> &'static [&'static str];
    fn grammar(&self) -> tree_sitter::Language;
    fn syntax(&self) -> &'static dyn Syntax;

    /// The parts of `source` that the settings say to read as blank space, in source order and on character
    /// boundaries. Everything, the parser included, sees spaces there. Default: none.
    fn ignored_text(&self, _source: &str, _settings: &ParseSettings) -> Vec<Range<usize>> {
        Vec::new()
    }

    /// Valid code in a file with errors that the grammar can read around when it is blank space: the parts of each form, on
    /// character boundaries and without line ends. Default: none.
    /// A form can hold others (C++: `V<S::*>::*`); only the outermost is read as blank space.
    fn unreadable_forms(&self, _file: &ParsedFile) -> Vec<Vec<Range<usize>>> {
        Vec::new()
    }

    /// Whether the parser takes other code for this function next to code it cannot read. Default: no.
    fn is_misread_function(&self, _unit: &Unit) -> bool {
        false
    }

    /// Doc comments are comments too; lines of code are counted around them.
    fn is_comment(&self, node: tree_sitter::Node) -> bool;

    /// The text of a plain line comment after its marker (`//`); `None` for any other node, doc comments and
    /// block comments included. Inline suppressions are read from these.
    fn line_comment_text<'source>(
        &self,
        node: tree_sitter::Node,
        source: &'source str,
    ) -> Option<&'source str>;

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

    /// Ids of `ERROR` / `MISSING` nodes that are valid code the grammar can't express (C++: `f(S s = {})`), recorded in
    /// the `ParsedFile` at parse time. Default: none.
    fn accepted_errors(&self, _file: &ParsedFile) -> Vec<usize> {
        Vec::new()
    }

    /// The lines (1-based, in source order) of each preprocessor line that the grammar takes together with the code below
    /// it, without an `ERROR` node. Default: none.
    fn swallowed_lines(&self, _file: &ParsedFile) -> Vec<RangeInclusive<usize>> {
        Vec::new()
    }

    /// Byte ranges of the file's test code, in source order; the whole file for a test file.
    fn test_ranges(&self, _file: &ParsedFile) -> Vec<Range<usize>> {
        Vec::new()
    }

    /// A test file by its path alone (a `tests/` folder, a `*_test.cpp` name), whatever its code says. Default: no.
    fn is_test_file(&self, _file: &ParsedFile) -> bool {
        false
    }

    /// A call of a function by its name, which would mean something else with a receiver before it. Default: no.
    fn is_bare_call(&self, _node: tree_sitter::Node) -> bool {
        false
    }

    /// A call where the tree lost what comes between the name and the arguments, so it is not a call of that name (C++:
    /// `exit.operator()(1)`). Default: no.
    fn has_unread_callee(&self, _node: tree_sitter::Node) -> bool {
        false
    }

    /// Statements that belong to no function, in source order: in a file with parse errors, what is left of a function or a
    /// test whose head the parser could not read. Default: none.
    fn statements_without_function(&self, _file: &ParsedFile) -> Vec<Range<usize>> {
        Vec::new()
    }

    /// The query source (`queries/<language>/<rule>.scm`) describing `pattern` in this language; see
    /// [`crate::PatternQuery`] for its conventions, [`crate::pattern_query`] for the compiled query. Default: none.
    fn pattern_source(&self, _pattern: Pattern) -> Option<&'static str> {
        None
    }

    /// A program run only while building the project (Rust `build.rs`), which reports errors by panicking.
    /// Default: none.
    fn is_build_script(&self, _file: &ParsedFile) -> bool {
        false
    }

    /// Every lint the file switches off, in source order. Default: none.
    fn lint_suppressions(&self, _file: &ParsedFile) -> Vec<LintSuppression> {
        Vec::new()
    }

    /// Every skipped test in the file, in source order, in test code or not. Default: none.
    fn skipped_tests(&self, _file: &ParsedFile) -> Vec<SkippedTest> {
        Vec::new()
    }

    /// The tests that the test runner runs: their line and what names them (`one`, `TEST(Math, Adds)`). A test helper is
    /// none. Default: none.
    fn tests(&self, _file: &ParsedFile) -> Vec<(usize, String)> {
        Vec::new()
    }

    /// The tests in the file whose body holds code but no assertion, in source order. Tests that [`skipped_tests`]
    /// finds are included; a language leaves out only the skips that it alone reads. A name in `added_assertions`
    /// asserts as a prefix of a called name. Default: none.
    ///
    /// [`skipped_tests`]: Self::skipped_tests
    fn tests_without_assertions(
        &self,
        _file: &ParsedFile,
        _added_assertions: &[String],
    ) -> Vec<TestWithoutAssertion> {
        Vec::new()
    }

    /// Each test that the parser reads, named as [`tests`] names it, with the assertions that
    /// [`tests_without_assertions`] recognises, in source order. Default: none.
    ///
    /// [`tests`]: Self::tests
    /// [`tests_without_assertions`]: Self::tests_without_assertions
    fn test_assertions(
        &self,
        _file: &ParsedFile,
        _added_assertions: &[String],
    ) -> Vec<TestAssertions> {
        Vec::new()
    }

    /// Whether exactly one class of the run's files has the scope of `qualified_name` (`shop::Cart` for
    /// `shop::Cart::count`), has no base class, and declares that member, never `virtual`, `override` or `final`: then no
    /// interface sets the member's signature. No when a file that the parser could not read can define a class of that
    /// name. Default: no.
    fn declares_plain_member(&self, _qualified_name: &str, _ctx: &Ctx) -> bool {
        false
    }

    /// The file unit first, then the functions in source order, repeated names numbered and test code marked.
    fn extract_units(&self, file: &ParsedFile) -> Vec<Unit> {
        let mut units = numbered_units(self, file);
        mark_test_units(&mut units, &self.test_ranges(file));
        units
    }

    /// The file ready for the engine: [`extract_units`](Self::extract_units), its test code, its `pierzu-ignore`
    /// comments, its lint suppressions and its skipped tests in test code.
    fn analyze(&self, path: RepoPath, parsed: ParsedFile) -> AnalyzedFile {
        let units = numbered_units(self, &parsed);
        let tests = self.test_ranges(&parsed);
        let suppressions = suppression_comments(self, &parsed);
        let lint_suppressions = self.lint_suppressions(&parsed);
        let skipped_tests = if tests.is_empty() {
            Vec::new()
        } else {
            self.skipped_tests(&parsed)
        };
        let is_test_file = self.is_test_file(&parsed);
        AnalyzedFile::new(path, parsed, units)
            .with_test_ranges(tests)
            .with_test_file(is_test_file)
            .with_suppression_comments(suppressions)
            .with_lint_suppressions(lint_suppressions)
            .with_skipped_tests(skipped_tests)
    }
}

fn numbered_units<L: Language + ?Sized>(language: &L, file: &ParsedFile) -> Vec<Unit> {
    let mut units = vec![Unit::file(language.file_unit_name(file), file)];
    units.extend(language.function_units(file));
    number_duplicate_names(&mut units[1..]);
    units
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
    fn analyzed_files_carry_their_test_code_and_marked_units() {
        let source = "fn prod() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
        let parsed = crate::parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
        let ranges = Rust.test_ranges(&parsed);
        let units = Rust.extract_units(&parsed);
        let file = Rust.analyze(RepoPath::new("src/a.rs").unwrap(), parsed);
        assert_eq!(file.test_ranges(), ranges);
        assert_eq!(file.units(), units);
        assert!(file.units().iter().any(|unit| unit.is_test));
    }

    #[test]
    fn analyzed_files_carry_their_lint_suppressions_and_skipped_tests() {
        let analyzed = |source: &str| {
            let parsed = crate::parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
            Rust.analyze(RepoPath::new("src/a.rs").unwrap(), parsed)
        };
        let with_tests = "#![allow(dead_code)]\n// #[test]\n#[cfg(test)]\nmod tests {\n    #[test]\n    #[ignore]\n    fn t() {}\n}\n";
        let file = analyzed(with_tests);
        let lints: Vec<usize> = file
            .lint_suppressions()
            .iter()
            .map(|found| found.line)
            .collect();
        let skipped: Vec<usize> = file
            .skipped_tests()
            .iter()
            .map(|found| found.line)
            .collect();
        assert_eq!(lints, [1]);
        assert_eq!(skipped, [6], "not the one outside test code");
        let without_tests = analyzed("#![allow(dead_code)]\n// #[test]\nfn f() {}\n");
        assert_eq!(without_tests.lint_suppressions().len(), 1);
        assert!(without_tests.skipped_tests().is_empty());
    }

    #[test]
    fn a_unit_owns_its_code_without_nested_functions_and_test_code() {
        let source = "fn outer() {\n    #[inline]\n    fn inner() {}\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
        let parsed = crate::parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
        let file = Rust.analyze(RepoPath::new("src/a.rs").unwrap(), parsed);
        let [file_unit, outer, inner, test] = file.units() else {
            panic!("{:?}", file.units());
        };
        let inner_span = source.find("#[inline]").unwrap()..source.find("}\n}").unwrap() + 1;
        let tests_span = source.find("#[cfg(test)]").unwrap()..source.len() - 1;
        assert_eq!(inner.bytes, inner_span);
        assert_eq!(file.code_of(outer).holes(), [inner_span]);
        assert_eq!(
            file.code_of(file_unit).holes(),
            [outer.bytes.clone(), tests_span]
        );
        assert!(file.code_of(test).holes().is_empty());
        let body = source.find("{}").unwrap();
        assert_eq!(file.innermost_function(&(body..body + 2)), Some(2));
        assert_eq!(file.innermost_function(&(0..1)), Some(1));
        assert_eq!(
            file.innermost_function(&(source.len() - 1..source.len())),
            None
        );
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
