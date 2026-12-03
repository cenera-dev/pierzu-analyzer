//! The `// SAFETY:` comment that says why unsafe code is sound, as clippy's `undocumented_unsafe_blocks` asks for it.

use super::Rust;
use crate::Language;
use crate::walk::{child_of_kind, last_row, starts_its_line};
use tree_sitter::Node;

/// An `unsafe` block, `unsafe fn` or `unsafe impl` with a `SAFETY:` comment on its own line directly above it, where
/// only attributes and other comments may stand between and no blank line; for a block, also above the `let`,
/// assignment or expression statement that it is the value of, or as its first line inside.
pub(super) fn has_safety_comment(unsafe_code: Node, source: &str) -> bool {
    match unsafe_code.kind() {
        "unsafe_block" => {
            opens_with_safety_comment(unsafe_code, source)
                || safety_comment_above(statement_of(unsafe_code), source)
        }
        "function_item" | "impl_item" => safety_comment_above(unsafe_code, source),
        _ => false,
    }
}

fn opens_with_safety_comment(unsafe_block: Node, source: &str) -> bool {
    child_of_kind(unsafe_block, "block")
        .and_then(|block| block.child(1))
        .is_some_and(|first| is_safety_comment(first, source))
}

fn statement_of(unsafe_block: Node) -> Node {
    let mut statement = unsafe_block;
    while let Some(parent) = statement.parent().filter(|parent| {
        matches!(
            parent.kind(),
            "let_declaration" | "expression_statement" | "assignment_expression"
        )
    }) {
        statement = parent;
    }
    statement
}

fn safety_comment_above(node: Node, source: &str) -> bool {
    let mut below = node;
    for above in std::iter::successors(node.prev_sibling(), Node::prev_sibling) {
        let is_next_line = last_row(above) + 1 >= below.start_position().row;
        let may_stand_between = matches!(
            above.kind(),
            "line_comment" | "block_comment" | "attribute_item"
        );
        if !is_next_line || !may_stand_between || !starts_its_line(above, source) {
            return false;
        }
        if is_safety_comment(above, source) {
            return true;
        }
        below = above;
    }
    false
}

fn is_safety_comment(node: Node, source: &str) -> bool {
    let after_opening = match node.kind() {
        "line_comment" => Rust.line_comment_text(node, source),
        "block_comment" => source
            .get(node.byte_range())
            .and_then(|text| text.strip_prefix("/*")),
        _ => None,
    };
    after_opening.is_some_and(|rest| rest.trim_start().starts_with("SAFETY:"))
}
