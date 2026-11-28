mod syntax;
mod test_code;
mod units;

use crate::{Language, Pattern, Syntax};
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

    fn pattern_source(&self, pattern: Pattern) -> Option<&'static str> {
        Some(match pattern {
            Pattern::TypeEscapes => include_str!("../queries/rust/type_escapes.scm"),
            Pattern::SwallowedErrors => include_str!("../queries/rust/swallowed_errors.scm"),
        })
    }
}
