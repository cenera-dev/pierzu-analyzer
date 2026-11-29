mod ignored_macro_uses;
mod lexer;
mod names;
mod skipped_tests;
mod suppressions;
mod syntax;
mod test_code;
mod units;

use crate::ignore_comments::after_double_slash;
use crate::paths::{file_name_only, relative_to};
use crate::pattern::pattern_sources;
use crate::{Language, LintSuppression, ParseSettings, Pattern, SkippedTest, Syntax};
use pierzu_core::{ParsedFile, Unit, error_nodes};
use std::ops::Range;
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

    fn ignored_text(&self, source: &str, settings: &ParseSettings) -> Vec<Range<usize>> {
        ignored_macro_uses::ignored_macro_uses(source, &settings.ignored_macros)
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

    /// The MISSING `;` of a Catch2 / doctest test macro call before its block.
    fn accepted_errors(&self, file: &ParsedFile) -> Vec<usize> {
        error_nodes(file.tree().root_node())
            .filter(|node| {
                node.is_missing()
                    && node
                        .parent()
                        .and_then(|statement| statement.next_named_sibling())
                        .is_some_and(|block| test_code::is_block_test(block, file.source()))
            })
            .map(|node| node.id())
            .collect()
    }

    fn test_ranges(&self, file: &ParsedFile) -> Vec<Range<usize>> {
        test_code::test_ranges(file)
    }

    fn is_bare_call(&self, node: tree_sitter::Node) -> bool {
        node.kind() == "call_expression"
    }

    fn statements_without_function(&self, file: &ParsedFile) -> Vec<Range<usize>> {
        test_code::statements_without_function(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;

    fn has_errors(source: &str) -> bool {
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_string()).unwrap();
        file.has_parse_errors()
    }

    #[test]
    fn the_catch2_test_form_is_not_a_parse_error() {
        assert!(!has_errors(
            "TEST_CASE(\"a\", \"[t]\") { SECTION(\"s\") { REQUIRE(1); } }\n"
        ));
        assert!(!has_errors("namespace n { SCENARIO(\"x\") {} }\n"));
    }

    #[test]
    fn other_errors_still_count() {
        assert!(has_errors("void f() { g(1) }\n"));
        assert!(has_errors("not_a_test(\"a\") {}\n"));
        assert!(has_errors("TEST_CASE(\"a\") {}\nint main( {\n"));
    }
}
