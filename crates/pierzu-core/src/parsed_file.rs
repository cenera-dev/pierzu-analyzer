use std::path::{Path, PathBuf};
use tree_sitter::Tree;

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
        }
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

    /// True when the parser had to recover from code it could not read (`ERROR` or `MISSING` nodes).
    pub fn has_parse_errors(&self) -> bool {
        self.tree.root_node().has_error()
    }
}
