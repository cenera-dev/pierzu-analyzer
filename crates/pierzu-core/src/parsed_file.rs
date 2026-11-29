use std::path::{Path, PathBuf};
use tree_sitter::{Node, Tree};

/// A source file parsed once. Every metric reads from it; nothing re-parses.
///
/// The fields are private so the tree always belongs to the source it was parsed from.
#[derive(Debug)]
pub struct ParsedFile {
    /// The path reports show (relative to the repository root when found by discovery).
    path: PathBuf,
    /// The path unit names are built from, chosen by the language so names don't depend on the analyzed folder
    /// (Rust: relative to the nearest crate). Defaults to the file name.
    name_path: PathBuf,
    language: &'static str,
    source: String,
    tree: Tree,
    /// Ids, not ranges: two zero-width MISSING nodes can share a position.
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

    /// Set by `pierzu_lang::parse_source_with` from the language; a file built with `new` alone accepts no error.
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

    /// Not always the text of the file: it has spaces where the configuration says to ignore something.
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// True when the parser had to recover from code it could not read (`ERROR` or `MISSING` nodes), except where
    /// the language accepts it.
    pub fn has_parse_errors(&self) -> bool {
        self.first_unaccepted_error(self.tree.root_node()).is_some()
    }

    /// The first `ERROR` or `MISSING` node inside `node`, in source order, that the language does not accept.
    pub fn first_unaccepted_error<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        self.unaccepted_errors(node).next()
    }

    pub fn unaccepted_errors<'tree>(&self, node: Node<'tree>) -> impl Iterator<Item = Node<'tree>> {
        error_nodes(node).filter(|error| !self.accepted_errors.contains(&error.id()))
    }
}

/// The `ERROR` and `MISSING` nodes inside a subtree, in source order. Only subtrees holding an error are
/// entered; an error-free subtree costs one check and no allocation.
pub fn error_nodes(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = if root.has_error() {
        vec![root]
    } else {
        Vec::new()
    };
    std::iter::from_fn(move || {
        while let Some(node) = stack.pop() {
            let start = stack.len();
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor).filter(|child| child.has_error()));
            stack[start..].reverse();
            if node.is_error() || node.is_missing() {
                return Some(node);
            }
        }
        None
    })
}
