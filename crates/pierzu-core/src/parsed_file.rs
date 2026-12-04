use std::collections::BTreeSet;
use std::ops::{Range, RangeInclusive};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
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
    /// Sorted. Ids, not ranges: two zero-width MISSING nodes can share a position.
    accepted_errors: Vec<usize>,
    blanked_code: Vec<BlankedCode>,
    swallowed_lines: Vec<RangeInclusive<usize>>,
    unreadable_code: OnceLock<Vec<UnreadableCode>>,
}

/// Code that `ParsedFile::source` has as blank space because the parser cannot read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlankedCode {
    pub start: usize,
    pub text: String,
}

#[derive(Debug)]
struct UnreadableCode {
    bytes: Range<usize>,
    /// 1-based.
    lines: RangeInclusive<usize>,
    /// After the last `;` or `}` before it.
    statement_start: usize,
    /// The first `;`, `{` or `}` after it.
    statement_end: usize,
    /// It has a `.`, `->` or `::`.
    may_hold_receiver: bool,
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
            blanked_code: Vec::new(),
            swallowed_lines: Vec::new(),
            unreadable_code: OnceLock::new(),
        }
    }

    /// Set by `pierzu_lang::parse_source_with` from the language; a file built with `new` alone accepts no error.
    pub fn with_accepted_errors(mut self, accepted_errors: Vec<usize>) -> Self {
        self.accepted_errors = accepted_errors;
        self.accepted_errors.sort_unstable();
        self.unreadable_code = OnceLock::new();
        self
    }

    /// In source order.
    pub fn with_blanked_code(mut self, blanked_code: Vec<BlankedCode>) -> Self {
        self.blanked_code = blanked_code;
        self
    }

    pub fn blanked_code(&self) -> &[BlankedCode] {
        &self.blanked_code
    }

    /// Lines (1-based, in source order) that the parser reads, without an error, as part of the preprocessor line they
    /// start with. They are reported as unreadable and change nothing that is measured.
    pub fn with_swallowed_lines(mut self, swallowed_lines: Vec<RangeInclusive<usize>>) -> Self {
        self.swallowed_lines = swallowed_lines;
        self
    }

    pub fn has_swallowed_lines(&self, lines: &RangeInclusive<usize>) -> bool {
        self.swallowed_lines
            .iter()
            .any(|swallowed| swallowed.start() <= lines.end() && lines.start() <= swallowed.end())
    }

    pub fn swallowed_lines(&self) -> &[RangeInclusive<usize>] {
        &self.swallowed_lines
    }

    pub fn is_fully_read(&self) -> bool {
        !self.has_parse_errors() && self.swallowed_lines.is_empty()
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

    /// Not always the text of the file: it has spaces where the configuration says to ignore something, and where valid
    /// code is blank for the parser (see [`ParsedFile::blanked_code`]).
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

    /// Whether `bytes` overlaps code the parser could not read, or such code follows it in the same statement.
    pub fn touches_unreadable_code(&self, bytes: &Range<usize>) -> bool {
        let is_complete = self
            .source
            .get(bytes.clone())
            .is_some_and(|text| text.ends_with(';'));
        let unreadable = self.unreadable_code();
        let from = unreadable.partition_point(|code| code.bytes.end < bytes.start);
        unreadable[from..]
            .iter()
            .take_while(|code| {
                let follows_in_statement = !is_complete && code.statement_start <= bytes.end;
                code.bytes.start < bytes.end || follows_in_statement
            })
            .any(|code| code.bytes.is_empty() || code.bytes.end > bytes.start)
    }

    /// Whether code the parser could not read comes before `node`, on its line or in its statement, and may hold the
    /// object or the scope of what `node` names.
    pub fn may_have_lost_receiver(&self, node: Node) -> bool {
        let line = node.start_position().row + 1;
        let unreadable = self.unreadable_code();
        let after = unreadable.partition_point(|code| code.bytes.end <= node.start_byte());
        let before = || unreadable[..after].iter().rev();
        let on_line = before()
            .take_while(|code| *code.lines.end() == line)
            .any(|code| code.may_hold_receiver || code.bytes.is_empty());
        if on_line {
            return true;
        }
        let last = before().find(|code| !code.bytes.is_empty());
        last.is_some_and(|code| {
            let ends_statement = self.source[code.bytes.clone()].ends_with([';', '}']);
            code.may_hold_receiver && !ends_statement && node.start_byte() <= code.statement_end
        })
    }

    pub fn has_unreadable_lines(&self, lines: &RangeInclusive<usize>) -> bool {
        let unreadable = self.unreadable_code();
        let first = unreadable.partition_point(|code| code.lines.end() < lines.start());
        unreadable
            .get(first)
            .is_some_and(|code| code.lines.start() <= lines.end())
    }

    /// The lines with code the parser could not read, and those that a preprocessor line swallows.
    pub fn unreadable_line_count(&self) -> usize {
        let unreadable = self.unreadable_code().iter().map(|code| &code.lines);
        let lines: BTreeSet<usize> = unreadable
            .chain(&self.swallowed_lines)
            .flat_map(Clone::clone)
            .collect();
        lines.len()
    }

    /// In source order, without those inside another one.
    fn unreadable_code(&self) -> &[UnreadableCode] {
        self.unreadable_code.get_or_init(|| {
            let mut unreadable: Vec<UnreadableCode> = self
                .unaccepted_errors(self.tree.root_node())
                .map(|error| UnreadableCode {
                    bytes: error.byte_range(),
                    lines: error.start_position().row + 1..=error.end_position().row + 1,
                    statement_start: 0,
                    statement_end: 0,
                    may_hold_receiver: [".", "->", "::"]
                        .iter()
                        .any(|access| self.source[error.byte_range()].contains(access)),
                })
                .collect();
            unreadable.dedup_by(|next, code| next.bytes.start < code.bytes.end);
            self.set_statements(&mut unreadable);
            unreadable
        })
    }

    fn set_statements(&self, unreadable: &mut [UnreadableCode]) {
        let mut ends = self
            .source
            .match_indices([';', '}'])
            .map(|(at, _)| at)
            .peekable();
        let mut start = 0;
        for code in unreadable.iter_mut() {
            while let Some(end) = ends.next_if(|&end| end < code.bytes.start) {
                start = end + 1;
            }
            code.statement_start = start;
        }
        let mut stops = self
            .source
            .match_indices([';', '{', '}'])
            .map(|(at, _)| at)
            .peekable();
        for code in unreadable {
            while stops.next_if(|&stop| stop < code.bytes.end).is_some() {}
            code.statement_end = stops.peek().copied().unwrap_or(self.source.len());
        }
    }

    /// The first `ERROR` or `MISSING` node inside `node`, in source order, that the language does not accept.
    pub fn first_unaccepted_error<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        self.unaccepted_errors(node).next()
    }

    pub fn unaccepted_errors<'tree>(&self, node: Node<'tree>) -> impl Iterator<Item = Node<'tree>> {
        error_nodes(node).filter(|error| self.accepted_errors.binary_search(&error.id()).is_err())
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
