mod accepted_errors;
mod accepted_forms;
mod assertions;
mod const_overload;
mod constant_result;
mod ignored_macro_uses;
mod ignored_macros;
mod lexer;
mod macro_definitions;
mod member_declarations;
mod names;
mod project_macros;
mod safety_comments;
mod skipped_tests;
mod suppressions;
mod swallowed_lines;
mod syntax;
mod test_code;
mod units;
mod unreadable_forms;

pub use ignored_macros::{IgnoredMacros, check_macro_name};
pub use project_macros::ProjectMacros;

use crate::ignore_comments::after_double_slash;
use crate::paths::{file_name_only, relative_to};
use crate::pattern::pattern_sources;
use crate::{IgnoredNames, Language, Pattern, Syntax, TestWithoutAssertion};
use pierzu_core::{Ctx, LintSuppression, ParsedFile, SkippedTest, TestAssertions, Unit};
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Cpp;

impl Language for Cpp {
    fn name(&self) -> &'static str {
        "cpp"
    }

    /// Sources, headers, inline/template implementation files and C++20 module interfaces. `.h` is treated as
    /// C++: C++ projects use it for most headers, and the C++ grammar reads C headers too.
    fn extensions(&self) -> &'static [&'static str] {
        &[
            "cpp", "cc", "cxx", "c++", "hpp", "hh", "hxx", "h++", "h", "ipp", "inl", "tpp", "cppm",
            "ixx",
        ]
    }

    fn grammar(&self) -> tree_sitter::Language {
        tree_sitter_cpp::LANGUAGE.into()
    }

    fn syntax(&self) -> &'static dyn Syntax {
        &syntax::CppSyntax
    }

    fn ignored_text(&self, source: &str, ignored_names: &IgnoredNames) -> Vec<Range<usize>> {
        ignored_macro_uses::ignored_macro_uses(source, ignored_names)
    }

    fn unreadable_forms(&self, file: &ParsedFile) -> Vec<Vec<Range<usize>>> {
        unreadable_forms::unreadable_forms(file)
    }

    /// `if (a) {..}` is read as a function named `if`.
    fn is_misread_function(&self, unit: &Unit) -> bool {
        let name = unit.name.rsplit("::").next();
        name.is_some_and(|name| matches!(name, "if" | "for" | "while" | "switch" | "catch"))
    }

    fn is_comment(&self, node: tree_sitter::Node) -> bool {
        node.kind() == "comment"
    }

    fn line_comment_text<'source>(
        &self,
        node: tree_sitter::Node,
        source: &'source str,
    ) -> Option<&'source str> {
        if node.kind() != "comment" {
            return None;
        }
        after_double_slash(node, source)
    }

    /// The path from the project root, which says whether the file is test code; the file name outside it.
    fn name_path(&self, path: &Path, project_root: &Path) -> PathBuf {
        relative_to(path, project_root).unwrap_or_else(|| file_name_only(path))
    }

    fn function_units(&self, file: &ParsedFile) -> Vec<Unit> {
        units::function_units(file)
    }

    fn pattern_source(&self, pattern: Pattern) -> Option<&'static str> {
        Some(pattern_sources!("cpp", pattern))
    }

    fn lint_suppressions(&self, file: &ParsedFile) -> Vec<LintSuppression> {
        suppressions::lint_suppressions(file)
    }

    fn skipped_tests(&self, file: &ParsedFile) -> Vec<SkippedTest> {
        skipped_tests::skipped_tests(file)
    }

    fn accepted_errors(&self, file: &ParsedFile) -> Vec<usize> {
        accepted_errors::accepted_errors(file)
    }

    fn swallowed_lines(&self, file: &ParsedFile) -> Vec<RangeInclusive<usize>> {
        swallowed_lines::swallowed_lines(file)
    }

    fn test_ranges(&self, file: &ParsedFile) -> Vec<Range<usize>> {
        test_code::test_ranges(file)
    }

    fn is_test_file(&self, file: &ParsedFile) -> bool {
        test_code::is_test_file(file.name_path())
    }

    fn tests(&self, file: &ParsedFile) -> Vec<(usize, String)> {
        test_code::macro_tests(file)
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

    fn declares_plain_member(&self, qualified_name: &str, ctx: &Ctx) -> bool {
        member_declarations::declares_plain_member(qualified_name, ctx)
    }

    fn is_bare_call(&self, node: tree_sitter::Node) -> bool {
        node.kind() == "call_expression"
    }

    fn has_unread_callee(&self, node: tree_sitter::Node) -> bool {
        accepted_forms::has_unread_callee(node)
    }

    fn statements_without_function(&self, file: &ParsedFile) -> Vec<Range<usize>> {
        test_code::statements_without_function(file)
    }
}
