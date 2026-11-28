//! Lines of code (spec §1.1): lines with at least one character that is neither whitespace nor part of a
//! comment. Doc comments are comments; a `//` inside a string is code.

use crate::{Language, language_named};
use pierzu_core::ParsedFile;
use std::ops::Range;

/// Counts the lines of code of any byte range of one file. Built once per file: it finds the comments once.
#[derive(Debug)]
pub struct CodeLines<'a> {
    source: &'a str,
    /// Sorted and disjoint: comments don't contain each other in the tree.
    comments: Vec<Range<usize>>,
}

impl<'a> CodeLines<'a> {
    pub fn new(language: &dyn Language, file: &'a ParsedFile) -> Self {
        Self {
            source: file.source(),
            comments: comments(language, file),
        }
    }

    /// Lines with code inside `bytes`, not counting code inside `excluded` (nested functions, test code). Range
    /// bounds are node or line boundaries of the file, so they fall on characters.
    pub fn count(&self, bytes: Range<usize>, excluded: &[Range<usize>]) -> usize {
        let on_char = |at: usize| self.source.is_char_boundary(at.min(self.source.len()));
        debug_assert!(
            std::iter::once(&bytes)
                .chain(excluded)
                .all(|range| on_char(range.start) && on_char(range.end)),
            "byte ranges must fall on characters"
        );
        let end = bytes.end.min(self.source.len());
        let mut excluded = excluded.to_vec();
        excluded.sort_unstable_by_key(|range| range.start);
        let mut comments = self.comments_in(&bytes).iter().peekable();
        let mut excluded = excluded.iter().peekable();
        let mut lines = 0;
        let mut at = bytes.start;
        while at < end {
            if let Some(range) = comments
                .next_if(|range| range.start <= at)
                .or_else(|| excluded.next_if(|range| range.start <= at))
            {
                at = at.max(range.end);
                continue;
            }
            let next_skip = [comments.peek(), excluded.peek()]
                .into_iter()
                .flatten()
                .map(|range| range.start);
            let gap_end = next_skip.fold(end, usize::min);
            let Some(gap) = self.source.get(at..gap_end) else {
                break;
            };
            match gap.find(|c: char| !c.is_whitespace()) {
                Some(offset) => {
                    lines += 1;
                    at = self.next_line_start(at + offset);
                }
                None => at = gap_end,
            }
        }
        lines
    }

    fn comments_in(&self, bytes: &Range<usize>) -> &[Range<usize>] {
        let first = self
            .comments
            .partition_point(|comment| comment.end <= bytes.start);
        let last = self
            .comments
            .partition_point(|comment| comment.start < bytes.end);
        &self.comments[first..last.max(first)]
    }

    fn next_line_start(&self, at: usize) -> usize {
        self.source
            .get(at..)
            .and_then(|rest| rest.find('\n'))
            .map_or(self.source.len(), |newline| at + newline + 1)
    }
}

fn comments(language: &dyn Language, file: &ParsedFile) -> Vec<Range<usize>> {
    let root = file.tree().root_node();
    let mut comments = Vec::new();
    let mut cursor = root.walk();
    let mut more = true;
    while more {
        let node = cursor.node();
        let comment = language.is_comment(node);
        if comment {
            comments.push(node.byte_range());
        }
        more = (!comment && cursor.goto_first_child())
            || crate::next_outside_subtree(&mut cursor, root);
    }
    comments
}

/// The file's lines of code outside its [`Language::test_ranges`]: what SZ-02 measures and what weighs a file in
/// the project's health score.
pub fn production_loc(file: &ParsedFile) -> usize {
    language_named(file.language()).map_or(0, |language| {
        CodeLines::new(language, file).count(0..file.source().len(), &language.test_ranges(file))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust, parse_source};

    fn parse(language: &dyn Language, source: &str) -> ParsedFile {
        parse_source(language, "sample".into(), source.to_string()).unwrap()
    }

    fn loc(language: &dyn Language, source: &str) -> usize {
        let file = parse(language, source);
        CodeLines::new(language, &file).count(0..source.len(), &[])
    }

    #[test]
    fn blank_lines_are_not_code() {
        assert_eq!(loc(&Rust, "\n  \n\t\nfn a() {}\n\n"), 1);
        assert_eq!(loc(&Cpp, "\n\r\n   \nint a;\r\n\r\n"), 1);
        assert_eq!(loc(&Rust, ""), 0);
    }

    #[test]
    fn line_comments_are_not_code() {
        assert_eq!(loc(&Rust, "// one\n  // two\nfn a() {}\n"), 1);
        assert_eq!(loc(&Cpp, "// one\n  // two\nint a;\n"), 1);
    }

    #[test]
    fn block_comments_spanning_lines_are_not_code() {
        let rust = "/* one\n\n   two */\nfn a() {\n    /* x */\n}\n";
        assert_eq!(loc(&Rust, rust), 2);
        let cpp = "/*\n * one\n */\nint a;\n";
        assert_eq!(loc(&Cpp, cpp), 1);
    }

    #[test]
    fn a_cpp_line_comment_continued_by_a_backslash_is_one_comment() {
        assert_eq!(loc(&Cpp, "// a \\\n continued\nint x;\n"), 1);
    }

    #[test]
    fn nested_rust_block_comments_are_one_comment() {
        assert_eq!(loc(&Rust, "/* a /* b */ c */\nfn a() {}\n"), 1);
    }

    #[test]
    fn doc_comments_are_not_code() {
        let source = "//! Crate docs.\n/// Item docs.\n/** Block docs. */\nfn a() {}\n";
        assert_eq!(loc(&Rust, source), 1);
    }

    #[test]
    fn code_with_a_comment_on_the_same_line_counts() {
        assert_eq!(loc(&Rust, "fn a() {} // trailing\n"), 1);
        assert_eq!(loc(&Rust, "/* leading */ fn a() {}\n"), 1);
        assert_eq!(loc(&Cpp, "int a; /* starts\n ends */ int b;\n"), 2);
        assert_eq!(loc(&Cpp, "int a; /* starts\n ends */\n"), 1);
    }

    #[test]
    fn a_comment_marker_inside_a_string_is_code() {
        let rust =
            "fn a() {\n    let url = \"http://x\";\n    let s = \"\n// still a string\n\";\n}\n";
        assert_eq!(loc(&Rust, rust), 6);
        assert_eq!(loc(&Cpp, "auto s = \"/* not a comment */\";\n"), 1);
    }

    #[test]
    fn counts_only_inside_the_range_and_outside_the_exclusions() {
        let source = "fn a() {\n    // x\n    1;\n}\nfn b() {}\n";
        let file = parse(&Rust, source);
        let lines = CodeLines::new(&Rust, &file);
        let b = source.find("fn b").unwrap();
        assert_eq!(lines.count(0..b, &[]), 3);
        assert_eq!(lines.count(b..source.len(), &[]), 1);
        let one = source.find("1;").unwrap();
        let statement = one..one + 2;
        assert_eq!(
            lines.count(0..source.len(), std::slice::from_ref(&statement)),
            3
        );
        assert_eq!(lines.count(0..source.len(), &[0..b, 0..1]), 1);
    }

    #[test]
    fn production_loc_leaves_out_test_code() {
        let source = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
        assert_eq!(production_loc(&parse(&Rust, source)), 1);
    }
}
