use tree_sitter::Node;

pub(crate) fn is_else_if(node: Node) -> bool {
    node.kind() == "if_statement" && node.parent().is_some_and(|p| p.kind() == "else_clause")
}

pub(crate) fn is_plain_else(node: Node) -> bool {
    node.kind() == "else_clause"
        && node
            .named_child(0)
            .is_some_and(|p| p.kind() != "if_statement")
}

pub(crate) fn has_operator(node: Node, op: &str) -> bool {
    node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|p| p.kind() == op)
}
