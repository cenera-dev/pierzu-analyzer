use std::path::{Path, PathBuf};
use tree_sitter::{Node, Tree};

/// A source file parsed once. Every metric reads from it; nothing re-parses.
///
/// The fields are private so the tree always belongs to the source it was parsed from.
#[derive(Debug)]
pub struct ParsedFile {
    /// The path reports show (relative to the analyzed root when found by discovery).
    path: PathBuf,
    /// The path unit names are built from, chosen by the language so names don't depend on the analyzed folder
    /// (Rust: relative to the nearest crate). Defaults to the file name.
    name_path: PathBuf,
    language: &'static str,
    source: String,
    tree: Tree,
    /// Ids of the ERROR / MISSING nodes the language accepts as valid code (C++: the Catch2 `;`). Ids, not
    /// ranges: two zero-width MISSING nodes can share a position.
    accepted_errors: Vec<usize>,
}

impl ParsedFile {
    /// `tree` must be the result of parsing `source`; byte offsets in the tree index into it.
    pub fn new(path: PathBuf, language: &'static str, source: String, tree: Tree) -> Self {
        let name_path = path.file_name().map(PathBuf::from).unwrap_or_default();
        Self {
            path,
            name_path,
            language,
            source,
            tree,
            accepted_errors: Vec::new(),
        }
    }

    /// Set by `pierzu_lang::parse_source` from the language; a file built with `new` alone accepts no error.
    pub fn with_accepted_errors(mut self, accepted_errors: Vec<usize>) -> Self {
        self.accepted_errors = accepted_errors;
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn with_name_path(mut self, name_path: PathBuf) -> Self {
        self.name_path = name_path;
        self
    }

    pub fn name_path(&self) -> &Path {
        &self.name_path
    }

    pub fn language(&self) -> &'static str {
        self.language
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// True when the parser had to recover from code it could not read (`ERROR` or `MISSING` nodes), except where
    /// the language accepts it.
    pub fn has_parse_errors(&self) -> bool {
        self.has_unaccepted_error(self.tree.root_node())
    }

    /// True when `node` holds an `ERROR` or `MISSING` node the language does not accept.
    pub fn has_unaccepted_error(&self, node: Node) -> bool {
        self.first_unaccepted_error(node).is_some()
    }

    /// The first `ERROR` or `MISSING` node inside `node`, in source order, that the language does not accept.
    pub fn first_unaccepted_error<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        error_nodes(node).find(|error| !self.accepted_errors.contains(&error.id()))
    }
}

/// The `ERROR` and `MISSING` nodes inside a subtree, in source order. Only subtrees holding an error are
/// entered, so an error-free tree costs one check.
pub fn error_nodes(root: Node<'_>) -> ErrorNodes<'_> {
    ErrorNodes { stack: vec![root] }
}

pub struct ErrorNodes<'tree> {
    stack: Vec<Node<'tree>>,
}

impl<'tree> Iterator for ErrorNodes<'tree> {
    type Item = Node<'tree>;

    fn next(&mut self) -> Option<Node<'tree>> {
        while let Some(node) = self.stack.pop() {
            if node.has_error() {
                let start = self.stack.len();
                let mut cursor = node.walk();
                self.stack.extend(node.children(&mut cursor));
                self.stack[start..].reverse();
            }
            if node.is_error() || node.is_missing() {
                return Some(node);
            }
        }
        None
    }
}
