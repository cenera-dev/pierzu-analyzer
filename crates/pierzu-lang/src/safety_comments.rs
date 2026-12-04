//! The `SAFETY:` comment that says why code that goes around the checks of the compiler is sound, in Rust and C++.

use crate::Language;
use crate::walk::{last_row, starts_its_line};
use tree_sitter::Node;

/// A `SAFETY:` comment on its own line in `above`: the comments (and, in Rust, the attributes) above `node`, nearest
/// first. No blank line may stand between.
pub(crate) fn safety_comment_above<'tree>(
    language: &impl Language,
    node: Node<'tree>,
    source: &str,
    above: impl IntoIterator<Item = Node<'tree>>,
) -> bool {
    let mut below = node;
    for above in above {
        let is_next_line = last_row(above) + 1 >= below.start_position().row;
        if !is_next_line || !starts_its_line(above, source) {
            return false;
        }
        if is_safety_comment(language, above, source) {
            return true;
        }
        below = above;
    }
    false
}

/// A `//` or `/*` comment, not a doc comment, whose text starts with `SAFETY:`.
pub(crate) fn is_safety_comment(language: &impl Language, node: Node, source: &str) -> bool {
    let block_comment_text = || {
        language
            .is_comment(node)
            .then(|| source.get(node.byte_range())?.strip_prefix("/*"))
            .flatten()
    };
    language
        .line_comment_text(node, source)
        .or_else(block_comment_text)
        .is_some_and(|text| text.trim_start().starts_with("SAFETY:"))
}
