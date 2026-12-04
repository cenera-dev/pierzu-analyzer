mod assertions;
mod attributes;
mod constant_result;
mod safety_comments;
mod skipped_tests;
mod suppressions;
mod syntax;
mod test_code;
mod units;
mod unreadable_forms;

use crate::ignore_comments::after_double_slash;
use crate::pattern::pattern_sources;
use crate::{Language, Pattern, Syntax, TestWithoutAssertion};
use pierzu_core::{LintSuppression, ParsedFile, SkippedTest, TestAssertions, Unit};
use std::ops::Range;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Rust;

impl Language for Rust {
    fn name(&self) -> &'static str {
        "rust"
    }

    fn extensions(&self) -> &'static [&'static str] {
        &["rs"]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_rust::LANGUAGE.into()
    }

    fn syntax(&self) -> &'static dyn Syntax {
        &syntax::RustSyntax
    }

    fn is_comment(&self, node: tree_sitter::Node) -> bool {
        matches!(node.kind(), "line_comment" | "block_comment")
    }

    /// Doc comments (`///`, `//!`) have named children (their marker and text); `////` is a plain comment.
    fn line_comment_text<'source>(
        &self,
        node: tree_sitter::Node,
        source: &'source str,
    ) -> Option<&'source str> {
        if node.kind() != "line_comment" || node.named_child_count() > 0 {
            return None;
        }
        after_double_slash(node, source)
    }

    fn unreadable_forms(&self, file: &ParsedFile) -> Vec<Vec<Range<usize>>> {
        unreadable_forms::unreadable_forms(file)
    }

    fn name_path(&self, path: &Path, project_root: &Path) -> PathBuf {
        units::crate_relative_path(path, project_root)
    }

    /// The module path (`crate`, `a::b`), as the fixtures name Rust file units.
    fn file_unit_name(&self, file: &ParsedFile) -> String {
        units::module_path(file.name_path()).join("::")
    }

    fn function_units(&self, file: &ParsedFile) -> Vec<Unit> {
        units::function_units(file)
    }

    fn test_ranges(&self, file: &ParsedFile) -> Vec<Range<usize>> {
        test_code::test_ranges(file)
    }

    fn is_test_file(&self, file: &ParsedFile) -> bool {
        test_code::is_test_file(file)
    }

    fn tests(&self, file: &ParsedFile) -> Vec<(usize, String)> {
        test_code::tests(file)
    }

    fn tests_without_assertions(
        &self,
        file: &ParsedFile,
        added_assertions: &[String],
    ) -> Vec<TestWithoutAssertion> {
        assertions::tests_without_assertions(file, added_assertions)
    }

    fn test_assertions(
        &self,
        file: &ParsedFile,
        added_assertions: &[String],
    ) -> Vec<TestAssertions> {
        assertions::test_assertions(file, added_assertions)
    }

    /// Any file named `build.rs`, wherever it is.
    fn is_build_script(&self, file: &ParsedFile) -> bool {
        file.path()
            .file_name()
            .is_some_and(|name| name == "build.rs")
    }

    fn pattern_source(&self, pattern: Pattern) -> Option<&'static str> {
        Some(pattern_sources!("rust", pattern))
    }

    fn lint_suppressions(&self, file: &ParsedFile) -> Vec<LintSuppression> {
        suppressions::lint_suppressions(file)
    }

    fn skipped_tests(&self, file: &ParsedFile) -> Vec<SkippedTest> {
        skipped_tests::skipped_tests(file)
    }
}
