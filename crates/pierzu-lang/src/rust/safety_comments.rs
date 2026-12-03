//! The `// SAFETY:` comment that says why unsafe code is sound, as clippy's `undocumented_unsafe_blocks` asks for it, and
//! the `# Safety` section of the doc of an `unsafe fn`, as `missing_safety_doc` asks for it.

use super::Rust;
use super::attributes::{attribute_of, comments_and_attributes_above, path};
use crate::Language;
use crate::walk::{
    child_of_kind, has_parent_of_kind, last_row, only_named_code_child, starts_its_line,
};
use tree_sitter::Node;

/// An `unsafe` block, `unsafe fn` or `unsafe impl` with a `SAFETY:` comment on its own line directly above it, where
/// only attributes and other comments may stand between and no blank line; for a block, also above what holds it, or
/// as its first line inside. An `unsafe fn` also with a `# Safety` heading in its doc comment, as clippy's
/// `missing_safety_doc` asks for it.
pub(super) fn has_safety_comment(unsafe_code: Node, source: &str) -> bool {
    match unsafe_code.kind() {
        "unsafe_block" => {
            opens_with_safety_comment(unsafe_code, source)
                || places_for_safety_comment(unsafe_code)
                    .into_iter()
                    .any(|place| safety_comment_above(place, source))
        }
        "function_item" => {
            safety_comment_above(unsafe_code, source) || has_safety_section(unsafe_code, source)
        }
        "impl_item" => safety_comment_above(unsafe_code, source),
        _ => false,
    }
}

fn opens_with_safety_comment(unsafe_block: Node, source: &str) -> bool {
    child_of_kind(unsafe_block, "block")
        .and_then(|block| block.child(1))
        .is_some_and(|first| is_safety_comment(first, source))
}

/// The `unsafe` block itself, and the statement, tail expression or match arm that holds it, where clippy's
/// `undocumented_unsafe_blocks` accepts the comment. Of the blocks on the way, only the braces of a closure whose whole
/// body is the `unsafe` block let the search go on.
fn places_for_safety_comment(unsafe_block: Node) -> Vec<Node> {
    let mut places = vec![unsafe_block];
    let mut holds_only_the_unsafe_block = true;
    let mut inner = unsafe_block;
    while let Some(parent) = inner.parent() {
        match parent.kind() {
            "let_declaration" | "match_arm" => {
                places.push(parent);
                break;
            }
            "block" => {
                places.push(inner);
                if !(holds_only_the_unsafe_block && is_whole_body_of_closure(parent, inner)) {
                    break;
                }
            }
            "closure_expression" if !holds_only_the_unsafe_block => break,
            "parenthesized_expression" | "expression_statement" => {}
            kind if kind.ends_with("_item") => break,
            _ => holds_only_the_unsafe_block = false,
        }
        inner = parent;
    }
    places
}

fn is_whole_body_of_closure(block: Node, node: Node) -> bool {
    has_parent_of_kind(block, "closure_expression")
        && only_named_code_child(block, |child| Rust.is_comment(child)) == Some(node)
}

fn safety_comment_above(node: Node, source: &str) -> bool {
    let mut below = node;
    for above in comments_and_attributes_above(node) {
        let is_next_line = last_row(above) + 1 >= below.start_position().row;
        if !is_next_line || !starts_its_line(above, source) {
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

fn has_safety_section(function: Node, source: &str) -> bool {
    let mut in_code_block = false;
    documentation_lines(function, source).any(|line| {
        if line.starts_with("```") || line.starts_with("~~~") {
            in_code_block = !in_code_block;
        }
        !in_code_block && is_safety_heading(line)
    })
}

/// The lines of the doc of `function`, in source order, trimmed, and without the `*` that starts a line of a `/** */`
/// comment.
fn documentation_lines<'a>(function: Node, source: &'a str) -> impl Iterator<Item = &'a str> {
    let above: Vec<Node> = comments_and_attributes_above(function).collect();
    above.into_iter().rev().flat_map(move |node| {
        let text = documentation_text(node, source).unwrap_or_default();
        let is_block_comment = node.kind() == "block_comment";
        text.lines().map(move |line| {
            let line = line.trim();
            match line.strip_prefix('*') {
                Some(rest) if is_block_comment => rest.trim(),
                _ => line,
            }
        })
    })
}
/// The text of an outer doc comment (`///`, `/** */`) or of a `#[doc = "..."]` attribute.
fn documentation_text<'a>(node: Node, source: &'a str) -> Option<&'a str> {
    let text = match node.kind() {
        "attribute_item" => {
            let attribute = attribute_of(node)?;
            if path(attribute, source) != Some("doc") {
                return None;
            }
            child_of_kind(attribute.child_by_field_name("value")?, "string_content")?
        }
        _ => node
            .child_by_field_name("outer")
            .and(node.child_by_field_name("doc"))?,
    };
    source.get(text.byte_range())
}

/// A Markdown heading of level 1 to 6 named `Safety`, without closing `#`s.
fn is_safety_heading(line: &str) -> bool {
    let title = line.trim_start_matches('#');
    let level = line.len() - title.len();
    (1..=6).contains(&level) && title.starts_with([' ', '\t']) && title.trim() == "Safety"
}
