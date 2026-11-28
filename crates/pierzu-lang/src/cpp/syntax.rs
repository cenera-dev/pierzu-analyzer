use crate::Syntax;
use tree_sitter::Node;

pub(super) struct CppSyntax;

impl Syntax for CppSyntax {
    fn is_opaque(&self, node: Node) -> bool {
        node.kind() == "function_definition"
    }

    fn is_conditional(&self, node: Node) -> bool {
        match node.kind() {
            "if_statement"
            | "for_statement"
            | "for_range_loop"
            | "while_statement"
            | "do_statement"
            | "conditional_expression"
            | "catch_clause" => true,
            "case_statement" => node.child_by_field_name("value").is_some(),
            _ => false,
        }
    }

    fn boolean_operators(&self, node: Node) -> usize {
        usize::from(
            node.kind() == "binary_expression"
                && node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| matches!(operator.kind(), "&&" | "||" | "and" | "or")),
        )
    }
}
