pub mod c;
pub mod functions;
pub mod parameters;
pub mod rust;

use std::path::Path;
use tree_sitter::{Node, Parser, Tree};

use crate::syntax::{c::CSyntax, rust::RustSyntax};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    C,
    Rust,
}

impl Language {
    pub fn from_path(path: &Path) -> Option<Language> {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("c" | "h") => Some(Language::C),
            Some("rs") => Some(Language::Rust),
            _ => None,
        }
    }

    fn grammar(self) -> tree_sitter::Language {
        match self {
            Language::C => tree_sitter_c::LANGUAGE.into(),
            Language::Rust => tree_sitter_rust::LANGUAGE.into(),
        }
    }

    pub fn syntax(self) -> &'static dyn Syntax {
        match self {
            Language::C => &CSyntax,
            Language::Rust => &RustSyntax,
        }
    }
}

pub fn parse(language: Language, source: &str) -> Tree {
    let mut parser = Parser::new();

    parser
        .set_language(&language.grammar())
        .expect("failed to load grammar");

    parser.parse(source, None).expect("parsing failed")
}

/// The questions the generic code asks about a language's syntax tree.
pub trait Syntax {
    fn is_function(&self, node: Node) -> bool;
    fn function_name(&self, func: Node, source: &str) -> String;
    fn is_decision(&self, node: Node) -> bool;
    /// Opens a nesting level (branches, loops, multi-way branches).
    fn is_nesting(&self, node: Node) -> bool;
    /// An `if` that continues an `else` chain, so it isn't one level deeper.
    fn is_else_if(&self, node: Node) -> bool;
    /// An `else` that isn't followed by `if` (cognitive complexity: +1, no nesting).
    fn is_plain_else(&self, node: Node) -> bool;
    /// Structures that score 1 + nesting in cognitive complexity and nest what's inside them.
    fn increments_nesting(&self, node: Node) -> bool;
    /// A jump to somewhere else in the function: C `goto`, Rust labeled `break` / `continue`.
    fn is_jump(&self, node: Node) -> bool;
    /// `Some("&&")` / `Some("||")` when the node is a short-circuit boolean operation, else `None`.
    fn boolean_operator(&self, node: Node) -> Option<&'static str>;
    /// A comment node (its lines count as comment, not code).
    fn is_comment(&self, node: Node) -> bool;
    /// Parameters a caller has to pass (C `(void)` is 0, Rust `self` receivers don't count).
    fn parameter_count(&self, func: Node, source: &str) -> usize;
}

/// Kept for the C tests; real code uses `parse`.
pub fn parse_c(source: &str) -> Tree {
    parse(Language::C, source)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_c_without_errors() {
        let src = "int x = 1;";
        let tree = parse_c(src);
        assert!(!tree.root_node().has_error());
        assert_eq!(tree.root_node().kind(), "translation_unit");
    }

    #[test]
    fn detects_syntax_errors() {
        let src = "int x =;";
        let tree = parse_c(src);
        assert!(tree.root_node().has_error());
    }

    #[test]
    fn language_from_extension() {
        assert_eq!(Language::from_path(Path::new("a.c")), Some(Language::C));
        assert_eq!(Language::from_path(Path::new("a.h")), Some(Language::C));
        assert_eq!(
            Language::from_path(Path::new("main.rs")),
            Some(Language::Rust)
        );
        assert_eq!(Language::from_path(Path::new("notes.txt")), None);
    }

    #[test]
    fn parses_rust() {
        let tree = parse(Language::Rust, "fn main() {}");
        assert!(!tree.root_node().has_error());
        assert_eq!(tree.root_node().kind(), "source_file");
    }
}
