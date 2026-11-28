use crate::Syntax;
use tree_sitter::Node;

pub(super) struct RustSyntax;

impl Syntax for RustSyntax {
    fn is_opaque(&self, node: Node) -> bool {
        matches!(node.kind(), "function_item" | "macro_invocation")
    }

    fn is_conditional(&self, node: Node) -> bool {
        matches!(
            node.kind(),
            "if_expression" | "while_expression" | "for_expression"
        )
    }

    fn extra_branches(&self, node: Node) -> usize {
        match node.kind() {
            "match_block" => {
                let mut cursor = node.walk();
                node.named_children(&mut cursor)
                    .filter(|child| child.kind() == "match_arm")
                    .count()
                    .saturating_sub(1)
            }
            "match_pattern" => usize::from(node.child_by_field_name("condition").is_some()),
            "let_declaration" => usize::from(node.child_by_field_name("alternative").is_some()),
            _ => 0,
        }
    }

    fn boolean_operators(&self, node: Node) -> usize {
        match node.kind() {
            "binary_expression" => usize::from(
                node.child_by_field_name("operator")
                    .is_some_and(|operator| matches!(operator.kind(), "&&" | "||")),
            ),
            // `if let Some(a) = x && cond`: the `&&` of a let chain is a token of the chain, not an expression.
            "let_chain" => {
                let mut cursor = node.walk();
                node.children(&mut cursor)
                    .filter(|child| child.kind() == "&&")
                    .count()
            }
            _ => 0,
        }
    }
}
