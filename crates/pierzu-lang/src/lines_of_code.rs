//! Lines of code: lines with at least one character that is neither whitespace nor part of a
//! comment. Doc comments are comments; a `//` inside a string is code.

use crate::{Language, language_named};
use pierzu_core::{AnalyzedFile, BlankedCode, CodeRegion, ParsedFile};
use std::ops::Range;

/// Counts the lines of code of byte ranges of one file, inside the range it was built for. It finds the comments
/// there once.
#[derive(Debug)]
pub struct CodeLines<'a> {
    source: &'a str,
    /// Is code too, although `source` has spaces there.
    blanked_code: &'a [BlankedCode],
    within: Range<usize>,
    /// Sorted and disjoint: comments don't contain each other in the tree.
    comments: Vec<Range<usize>>,
}

impl<'a> CodeLines<'a> {
    pub fn new(language: &dyn Language, file: &'a ParsedFile) -> Self {
        Self::within(language, file, 0..file.source().len())
    }

    /// Counts only inside `bytes`: finds the comments there and not in the rest of the file, so measuring one
    /// function doesn't walk the whole tree.
    pub fn within(language: &dyn Language, file: &'a ParsedFile, bytes: Range<usize>) -> Self {
        Self {
            source: file.source(),
            blanked_code: file.blanked_code(),
            comments: comments(language, file, &bytes),
            within: bytes,
        }
    }

    /// Lines with code in `region`, which must lie inside the range the counter was built for. Region bounds are
    /// node or line boundaries of the file, so they fall on characters.
    pub fn count(&self, region: &CodeRegion) -> usize {
        let bytes = region.span();
        debug_assert!(
            self.within.start <= bytes.start && bytes.end <= self.within.end,
            "a counter only knows the comments of its own range"
        );
        let on_char = |at: usize| self.source.is_char_boundary(at.min(self.source.len()));
        debug_assert!(
            std::iter::once(bytes)
                .chain(region.holes())
                .all(|range| on_char(range.start) && on_char(range.end)),
            "byte ranges must fall on characters"
        );
        let end = bytes.end.min(self.source.len());
        let mut comments = self.comments_in(bytes).iter().peekable();
        let mut excluded = region.holes().iter().peekable();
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
            match self.next_code(at..gap_end) {
                Some(code) => {
                    lines += 1;
                    at = self.next_line_start(code);
                }
                None => at = gap_end,
            }
        }
        lines
    }

    fn next_code(&self, bytes: Range<usize>) -> Option<usize> {
        let gap = self.source.get(bytes.clone())?;
        let written = gap
            .find(|c: char| !c.is_whitespace())
            .map(|offset| bytes.start + offset);
        written
            .into_iter()
            .chain(self.first_blanked_code_in(bytes))
            .min()
    }

    fn first_blanked_code_in(&self, bytes: Range<usize>) -> Option<usize> {
        let next = self
            .blanked_code
            .partition_point(|code| code.start < bytes.start);
        let start = self.blanked_code.get(next)?.start;
        (start < bytes.end).then_some(start)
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

fn comments(language: &dyn Language, file: &ParsedFile, bytes: &Range<usize>) -> Vec<Range<usize>> {
    let root = file.tree().root_node();
    let mut comments = Vec::new();
    let mut cursor = root.walk();
    let mut more = true;
    // Nodes come in source order and the walk enters only children that end after `bytes.start`, so it visits
    // the path down to the range and the range itself, never the rest of the file.
    while more {
        let node = cursor.node();
        if bytes.end <= node.start_byte() {
            break;
        }
        let comment = language.is_comment(node);
        if comment {
            comments.push(node.byte_range());
        }
        more = (!comment && cursor.goto_first_child_for_byte(bytes.start).is_some())
            || crate::next_outside_subtree(&mut cursor, root);
    }
    comments
}

/// The file's lines of code outside its test code: what file_length measures and what weighs a file in the project's
/// health score.
pub fn production_lines_of_code(file: &AnalyzedFile) -> usize {
    let parsed = file.parsed();
    language_named(parsed.language()).map_or(0, |language| {
        CodeLines::new(language, parsed).count(&file.production_code())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust, parse_source};
    use pierzu_core::RepoPath;

    fn parse(language: &dyn Language, source: &str) -> ParsedFile {
        parse_source(language, "sample".into(), source.to_string()).unwrap()
    }

    fn code_lines(language: &dyn Language, source: &str) -> usize {
        let file = parse(language, source);
        CodeLines::new(language, &file).count(&(0..source.len()).into())
    }

    #[test]
    fn blank_lines_are_not_code() {
        assert_eq!(code_lines(&Rust, "\n  \n\t\nfn a() {}\n\n"), 1);
        assert_eq!(code_lines(&Cpp, "\n\r\n   \nint a;\r\n\r\n"), 1);
        assert_eq!(code_lines(&Rust, ""), 0);
    }

    #[test]
    fn line_comments_are_not_code() {
        assert_eq!(code_lines(&Rust, "// one\n  // two\nfn a() {}\n"), 1);
        assert_eq!(code_lines(&Cpp, "// one\n  // two\nint a;\n"), 1);
    }

    #[test]
    fn block_comments_spanning_lines_are_not_code() {
        let rust = "/* one\n\n   two */\nfn a() {\n    /* x */\n}\n";
        assert_eq!(code_lines(&Rust, rust), 2);
        let cpp = "/*\n * one\n */\nint a;\n";
        assert_eq!(code_lines(&Cpp, cpp), 1);
    }

    #[test]
    fn a_cpp_line_comment_continued_by_a_backslash_is_one_comment() {
        assert_eq!(code_lines(&Cpp, "// a \\\n continued\nint x;\n"), 1);
    }

    #[test]
    fn nested_rust_block_comments_are_one_comment() {
        assert_eq!(code_lines(&Rust, "/* a /* b */ c */\nfn a() {}\n"), 1);
    }

    #[test]
    fn doc_comments_are_not_code() {
        let source = "//! Crate docs.\n/// Item docs.\n/** Block docs. */\nfn a() {}\n";
        assert_eq!(code_lines(&Rust, source), 1);
    }

    #[test]
    fn code_with_a_comment_on_the_same_line_counts() {
        assert_eq!(code_lines(&Rust, "fn a() {} // trailing\n"), 1);
        assert_eq!(code_lines(&Rust, "/* leading */ fn a() {}\n"), 1);
        assert_eq!(code_lines(&Cpp, "int a; /* starts\n ends */ int b;\n"), 2);
        assert_eq!(code_lines(&Cpp, "int a; /* starts\n ends */\n"), 1);
    }

    #[test]
    fn a_comment_marker_inside_a_string_is_code() {
        let rust =
            "fn a() {\n    let url = \"http://x\";\n    let s = \"\n// still a string\n\";\n}\n";
        assert_eq!(code_lines(&Rust, rust), 6);
        assert_eq!(code_lines(&Cpp, "auto s = \"/* not a comment */\";\n"), 1);
    }

    #[test]
    fn counts_only_inside_the_range_and_outside_the_exclusions() {
        let source = "fn a() {\n    // x\n    1;\n}\nfn b() {}\n";
        let file = parse(&Rust, source);
        let lines = CodeLines::new(&Rust, &file);
        let b = source.find("fn b").unwrap();
        assert_eq!(lines.count(&(0..b).into()), 3);
        assert_eq!(lines.count(&(b..source.len()).into()), 1);
        let one = source.find("1;").unwrap();
        let statement = one..one + 2;
        assert_eq!(
            lines.count(&CodeRegion::new(0..source.len(), [statement])),
            3
        );
        assert_eq!(
            lines.count(&CodeRegion::new(0..source.len(), [0..b, 0..1])),
            1
        );
    }

    #[test]
    fn a_counter_within_a_range_sees_the_comments_there() {
        let source = "// a\nfn a() {}\n/* b\n */\nfn b() {\n    // c\n    /* d */ 1;\n}\n";
        let file = parse(&Rust, source);
        let b = source.find("/* b").unwrap();
        let lines = CodeLines::within(&Rust, &file, b..source.len());
        assert_eq!(lines.count(&(b..source.len()).into()), 3);
        assert_eq!(lines.comments.len(), 3);
    }

    #[test]
    fn production_lines_of_code_leaves_out_test_code() {
        let source = "fn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
        let file = Rust.analyze(RepoPath::new("a.rs").unwrap(), parse(&Rust, source));
        assert_eq!(production_lines_of_code(&file), 1);
    }
}
