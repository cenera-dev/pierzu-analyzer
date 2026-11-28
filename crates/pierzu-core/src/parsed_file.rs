use std::path::{Path, PathBuf};
use tree_sitter::Tree;

/// A source file parsed once. Every metric reads from it; nothing re-parses.
///
/// The fields are private so the tree always belongs to the source it was parsed from.
#[derive(Debug)]
pub struct ParsedFile {
    path: PathBuf,
    language: &'static str,
    source: String,
    tree: Tree,
}

impl ParsedFile {
    /// `tree` must be the result of parsing `source`; byte offsets in the tree index into it.
    pub fn new(path: PathBuf, language: &'static str, source: String, tree: Tree) -> Self {
        Self {
            path,
            language,
            source,
            tree,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Name of the language that parsed it (e.g. `"rust"`, `"cpp"`).
    pub fn language(&self) -> &'static str {
        self.language
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// True when the parser had to recover from code it could not read (`ERROR` or `MISSING` nodes).
    pub fn has_parse_errors(&self) -> bool {
        self.tree.root_node().has_error()
    }
}
