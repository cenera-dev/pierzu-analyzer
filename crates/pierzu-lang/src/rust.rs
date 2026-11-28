mod attributes;
mod skipped_tests;
mod suppressions;
mod syntax;
mod test_code;
mod units;

use crate::ignore_comments::after_double_slash;
use crate::{Language, LintSuppression, Pattern, SkippedTest, Syntax};
use pierzu_core::{ParsedFile, Unit};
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

    /// Any file named `build.rs`, wherever it is.
    fn is_build_script(&self, file: &ParsedFile) -> bool {
        file.path()
            .file_name()
            .is_some_and(|name| name == "build.rs")
    }

    fn pattern_source(&self, pattern: Pattern) -> Option<&'static str> {
        Some(match pattern {
            Pattern::UnsafeCode => include_str!("../queries/rust/unsafe_code.scm"),
            Pattern::SwallowedErrors => include_str!("../queries/rust/swallowed_errors.scm"),
            Pattern::PanickingShortcuts => {
                include_str!("../queries/rust/panicking_shortcuts.scm")
            }
            Pattern::Stubs => include_str!("../queries/rust/stubs.scm"),
        })
    }

    fn lint_suppressions(&self, file: &ParsedFile) -> Vec<LintSuppression> {
        suppressions::lint_suppressions(file)
    }

    fn skipped_tests(&self, file: &ParsedFile) -> Vec<SkippedTest> {
        skipped_tests::skipped_tests(file)
    }
}
