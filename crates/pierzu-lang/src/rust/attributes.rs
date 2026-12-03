//! Reading Rust attributes (`#[path(arguments)]`), shared by test-code detection and lint suppressions.

use tree_sitter::Node;

/// Where `item` starts with its attributes: its earliest `#[...]`, or itself.
pub(super) fn first_attribute_or_itself(item: Node) -> Node {
    attribute_items_above(item).last().unwrap_or(item)
}

/// The `#[...]` items directly above `item`, nearest first; comments between them don't end the run.
pub(super) fn attribute_items_above<'tree>(item: Node<'tree>) -> impl Iterator<Item = Node<'tree>> {
    comments_and_attributes_above(item).filter(|node| node.kind() == "attribute_item")
}

/// The `#[...]` items and comments directly above `item`, nearest first.
pub(super) fn comments_and_attributes_above<'tree>(
    item: Node<'tree>,
) -> impl Iterator<Item = Node<'tree>> {
    std::iter::successors(item.prev_sibling(), |node| node.prev_sibling()).take_while(|node| {
        matches!(
            node.kind(),
            "attribute_item" | "line_comment" | "block_comment"
        )
    })
}

/// The `attribute` inside an `attribute_item` or `inner_attribute_item`.
pub(super) fn attribute_of(attribute_item: Node) -> Option<Node> {
    let mut cursor = attribute_item.walk();
    attribute_item
        .named_children(&mut cursor)
        .find(|child| child.kind() == "attribute")
}

/// The attribute's path as written (`allow`, `my_tool::allow`) and its argument token tree, when it has one.
pub(super) fn path_and_arguments<'tree>(
    attribute: Node<'tree>,
    source: &'tree str,
) -> Option<(&'tree str, Node<'tree>)> {
    let arguments = attribute.child_by_field_name("arguments")?;
    Some((path(attribute, source)?, arguments))
}

/// The attribute's path as written.
pub(super) fn path<'tree>(attribute: Node, source: &'tree str) -> Option<&'tree str> {
    attribute
        .named_child(0)
        .map(|path| &source[path.byte_range()])
}

/// A test attribute: its path ends in `test` (`#[test]`, `#[tokio::test]`; not `#[test_case]`) or in `rstest`.
pub(super) fn is_test_attribute(attribute: Node, source: &str) -> bool {
    matches!(last_segment(attribute, source), Some("test" | "rstest"))
}

/// The last name of the attribute's path: `test` in `#[tokio::test]`.
fn last_segment<'source>(attribute: Node, source: &'source str) -> Option<&'source str> {
    let segment = attribute.named_child(0).and_then(last_path_name)?;
    Some(&source[segment.byte_range()])
}

/// The last name of a path: `assert_eq` in `pretty_assertions::assert_eq`.
pub(super) fn last_path_name(path: Node) -> Option<Node> {
    match path.kind() {
        "identifier" => Some(path),
        "scoped_identifier" => path.child_by_field_name("name"),
        _ => None,
    }
}

/// The comma-separated elements of a token tree, each as its tokens and nested token trees.
pub(super) fn elements(token_tree: Node) -> Vec<Vec<Node>> {
    let mut cursor = token_tree.walk();
    let children: Vec<Node> = token_tree.children(&mut cursor).collect();
    let inside = children
        .get(1..children.len().saturating_sub(1))
        .unwrap_or_default();
    inside
        .split(|token| token.kind() == ",")
        .filter(|element| !element.is_empty())
        .map(<[Node]>::to_vec)
        .collect()
}

/// `a::b` when `tokens` are only identifiers and `::`; `None` for anything else (`reason = ".."`).
pub(super) fn path_text(tokens: &[Node], source: &str) -> Option<String> {
    let is_path = !tokens.is_empty()
        && tokens
            .iter()
            .all(|token| matches!(token.kind(), "identifier" | "::"));
    is_path.then(|| {
        tokens
            .iter()
            .map(|token| &source[token.byte_range()])
            .collect()
    })
}
