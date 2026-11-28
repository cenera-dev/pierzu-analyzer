//! Reading Rust attributes (`#[path(arguments)]`), shared by test-code detection and lint suppressions.

use tree_sitter::Node;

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
    let path = attribute.named_child(0)?;
    let arguments = attribute.child_by_field_name("arguments")?;
    Some((&source[path.byte_range()], arguments))
}
