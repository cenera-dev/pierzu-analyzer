//! Code as text without its layout and comments, to see whether a change changes it.

use super::unit_text::pieces;
use crate::{AnalyzedFile, ParsedFile};
use std::ops::Range;
use tree_sitter::Node;

/// The words of the production code of `file`, without the comments that `is_comment` finds, joined by one space: the same
/// for two files whose production code differs only in white space and comments.
pub fn production_code_words(file: &AnalyzedFile, is_comment: impl Fn(Node) -> bool) -> String {
    let source = file.parsed().source();
    let production = production_parts(file);
    let pieces = pieces(file.parsed().tree(), source.len(), is_comment);
    let mut words = Vec::new();
    let mut first = 0;
    for piece in pieces {
        first += production[first..].partition_point(|part| part.end <= piece.start);
        let overlapping = production[first..]
            .iter()
            .take_while(|part| part.start < piece.end);
        for part in overlapping {
            let inside = piece.start.max(part.start)..piece.end.min(part.end);
            words.extend(source.get(inside).unwrap_or_default().split_whitespace());
        }
    }
    words.join(" ")
}

/// The code of a file without the comments that `is_comment` finds, read once to give the words of any part of it.
pub struct CodeWords<'a> {
    source: &'a str,
    pieces: Vec<Range<usize>>,
}

impl<'a> CodeWords<'a> {
    pub fn new(file: &'a ParsedFile, is_comment: impl Fn(Node) -> bool) -> Self {
        let source = file.source();
        let pieces = pieces(file.tree(), source.len(), is_comment);
        Self { source, pieces }
    }

    /// The words of `bytes`, from where a node starts to where one ends, joined by one space: the same for two such
    /// texts that differ only in white space and comments.
    pub fn of(&self, bytes: Range<usize>) -> String {
        let from = self
            .pieces
            .partition_point(|piece| piece.start < bytes.start);
        let to = self.pieces.partition_point(|piece| piece.start < bytes.end);
        let inside = self.pieces.get(from..to).unwrap_or_default();
        let words = inside.iter().flat_map(|piece| {
            let text = self.source.get(piece.clone()).unwrap_or_default();
            text.split_whitespace()
        });
        words.collect::<Vec<_>>().join(" ")
    }
}

/// The byte ranges of the file outside its test code, in source order.
fn production_parts(file: &AnalyzedFile) -> Vec<Range<usize>> {
    let code = file.production_code();
    let mut parts = Vec::new();
    let mut from = code.span().start;
    for hole in code.holes() {
        parts.push(from..hole.start);
        from = hole.end;
    }
    parts.push(from..code.span().end);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RepoPath;
    use std::path::PathBuf;

    fn production_of(source: &str) -> String {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();
        let parsed = ParsedFile::new(PathBuf::from("a.rs"), "rust", source.to_owned(), tree);
        let tests = source.find("mod tests").map(|start| start..source.len());
        let file = AnalyzedFile::new(RepoPath::new("a.rs").unwrap(), parsed, Vec::new());
        let is_comment = |node: Node| node.kind().ends_with("_comment");
        production_code_words(
            &file.with_test_ranges(tests.into_iter().collect()),
            is_comment,
        )
    }

    #[test]
    fn production_code_has_no_comments_and_no_test_code() {
        let code = production_of("fn f() {\n    a(); // why\n}\n");
        assert_eq!(code, production_of("/* f */\nfn f() { a(); }"));
        assert_eq!(
            code,
            production_of("fn f() { a(); }\nmod tests { fn t() {} }\n")
        );
        assert_ne!(code, production_of("fn f() { b(); }"));
        assert_ne!(code, production_of("fn f() { a(); \"// why\" }"));
    }

    fn second_function_words(source: &str) -> String {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();
        let second = tree.root_node().named_child(1).unwrap().byte_range();
        let parsed = ParsedFile::new(PathBuf::from("a.rs"), "rust", source.to_owned(), tree);
        let is_comment = |node: Node| node.kind().ends_with("_comment");
        CodeWords::new(&parsed, is_comment).of(second)
    }

    #[test]
    fn the_words_of_a_part_are_without_layout_comments_and_the_code_around_it() {
        let words = second_function_words("fn a() {}\nfn b() {\n    c(1); // why\n}\nfn d() {}");
        assert_eq!(words, "fn b ( ) { c ( 1 ) ; }");
        assert_eq!(
            words,
            second_function_words("fn x() { y() }\nfn b() { c(1); /* b */\n}")
        );
        assert_ne!(words, second_function_words("fn a() {}\nfn b() { c(2); }"));
    }

    #[test]
    fn code_that_the_parser_cannot_read_is_production_code() {
        let unreadable = |value: u8| production_of(&format!("fn f() {{ @ total({value}) }}\n"));
        assert_ne!(unreadable(41), unreadable(42));
    }
}
