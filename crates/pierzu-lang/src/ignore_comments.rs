//! Finding the `pierzu-ignore` comments of a file; `pierzu_core` decides what they suppress.

use crate::{Language, next_outside_subtree};
use pierzu_core::{ParsedFile, SUPPRESSION_MARKER, SuppressionComment};
use std::ops::RangeInclusive;
use tree_sitter::Node;

/// Every plain line comment of `file` that starts with `pierzu-ignore`, in source order.
pub(crate) fn suppression_comments<L: Language + ?Sized>(
    language: &L,
    file: &ParsedFile,
) -> Vec<SuppressionComment> {
    let source = file.source();
    let mut comments = Vec::new();
    if !source.contains(SUPPRESSION_MARKER) {
        return comments;
    }
    let root = file.tree().root_node();
    let mut cursor = root.walk();
    let mut more = true;
    while more {
        let node = cursor.node();
        let is_comment = language.is_comment(node);
        if let Some(text) = language.line_comment_text(node, source) {
            comments.extend(SuppressionComment::new(
                node.start_position().row + 1,
                text,
                starts_its_line(node, source),
                code_lines_below(language, node),
            ));
        }
        more =
            (!is_comment && cursor.goto_first_child()) || next_outside_subtree(&mut cursor, root);
    }
    comments
}

/// The text of `node` after a leading `//`, for languages whose line comments start with it.
pub(crate) fn after_double_slash<'source>(
    node: Node,
    source: &'source str,
) -> Option<&'source str> {
    source.get(node.byte_range())?.strip_prefix("//")
}

fn starts_its_line(node: Node, source: &str) -> bool {
    let line_start = node.start_byte() - node.start_position().column;
    source
        .get(line_start..node.start_byte())
        .is_some_and(|before| before.trim().is_empty())
}

/// The 1-based lines of the node after `comment` and the comments right under it (other suppressions, doc
/// comments); `None` when a blank line or the end of a block comes first, or nothing follows.
fn code_lines_below<L: Language + ?Sized>(
    language: &L,
    comment: Node,
) -> Option<RangeInclusive<usize>> {
    let mut previous_row = last_row(comment);
    let mut next = comment.next_sibling();
    while let Some(node) = next {
        // An unnamed sibling is punctuation, such as the `}` closing the block.
        if !node.is_named() || node.start_position().row != previous_row + 1 {
            return None;
        }
        if !language.is_comment(node) {
            return Some(node.start_position().row + 1..=last_row(node) + 1);
        }
        previous_row = last_row(node);
        next = node.next_sibling();
    }
    None
}

/// The 0-based last row holding a character of `node`; a Rust doc comment's range ends after its newline.
fn last_row(node: Node) -> usize {
    let (start, end) = (node.start_position(), node.end_position());
    if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust, parse_source};

    fn found(language: &dyn Language, source: &str) -> Vec<SuppressionComment> {
        let file = parse_source(language, "sample".into(), source.to_owned()).unwrap();
        suppression_comments(language, &file)
    }

    fn at(
        line: usize,
        text: &str,
        own_line: bool,
        code_lines: Option<RangeInclusive<usize>>,
    ) -> SuppressionComment {
        SuppressionComment::new(line, text, own_line, code_lines).unwrap()
    }

    #[test]
    fn finds_plain_rust_line_comments_only() {
        let source = "\
// pierzu-ignore cyclomatic_complexity: a
/// pierzu-ignore cyclomatic_complexity: doc
//! pierzu-ignore cyclomatic_complexity: inner doc
/* pierzu-ignore cyclomatic_complexity: block */
//// pierzu-ignore cyclomatic_complexity: four slashes are not one
fn f() {
    let x = g(); // pierzu-ignore panicking_shortcuts: trailing
    // ordinary comment
        //pierzu-ignore panicking_shortcuts: indented
    h();
}
";
        assert_eq!(
            found(&Rust, source),
            [
                at(
                    1,
                    "pierzu-ignore cyclomatic_complexity: a",
                    true,
                    Some(6..=11)
                ),
                at(
                    7,
                    "pierzu-ignore panicking_shortcuts: trailing",
                    false,
                    Some(10..=10)
                ),
                at(
                    9,
                    "pierzu-ignore panicking_shortcuts: indented",
                    true,
                    Some(10..=10)
                ),
            ]
        );
    }

    #[test]
    fn applies_to_the_code_below_attributes_doc_comments_and_other_suppressions() {
        let source = "\
// pierzu-ignore cyclomatic_complexity: a
// pierzu-ignore panicking_shortcuts: b
/// Docs.
#[inline]
// pierzu-ignore cognitive_complexity: c
fn f() {}

// pierzu-ignore cyclomatic_complexity: blank line below

fn g() {
    // pierzu-ignore panicking_shortcuts: split chain
    let v = x
        .unwrap();
    // pierzu-ignore panicking_shortcuts: end of block
}
// pierzu-ignore cyclomatic_complexity: end of file
";
        assert_eq!(
            found(&Rust, source),
            [
                at(
                    1,
                    "pierzu-ignore cyclomatic_complexity: a",
                    true,
                    Some(4..=4)
                ),
                at(2, "pierzu-ignore panicking_shortcuts: b", true, Some(4..=4)),
                at(
                    5,
                    "pierzu-ignore cognitive_complexity: c",
                    true,
                    Some(6..=6)
                ),
                at(
                    8,
                    "pierzu-ignore cyclomatic_complexity: blank line below",
                    true,
                    None
                ),
                at(
                    11,
                    "pierzu-ignore panicking_shortcuts: split chain",
                    true,
                    Some(12..=13)
                ),
                at(
                    14,
                    "pierzu-ignore panicking_shortcuts: end of block",
                    true,
                    None
                ),
                at(
                    16,
                    "pierzu-ignore cyclomatic_complexity: end of file",
                    true,
                    None
                ),
            ]
        );
    }

    #[test]
    fn finds_cpp_line_comments_but_not_block_comments() {
        let source = "\
// pierzu-ignore cyclomatic_complexity: a
/* pierzu-ignore cyclomatic_complexity: block */
template <typename T>
int f() { return 0; } // pierzu-ignore cyclomatic_complexity: trailing
";
        assert_eq!(
            found(&Cpp, source),
            [
                at(
                    1,
                    "pierzu-ignore cyclomatic_complexity: a",
                    true,
                    Some(3..=4)
                ),
                at(
                    4,
                    "pierzu-ignore cyclomatic_complexity: trailing",
                    false,
                    None
                ),
            ]
        );
    }
}
