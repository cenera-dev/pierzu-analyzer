use super::Syntax;
use tree_sitter::Node;

pub struct CSyntax;

impl Syntax for CSyntax {
    fn is_function(&self, node: Node) -> bool {
        node.kind() == "function_definition"
    }

    fn function_name(&self, func: Node, source: &str) -> String {
        // The name is at the end of the declarator chain: `char **split(...)` → split
        let mut node = func;
        while let Some(declarator) = node.child_by_field_name("declarator") {
            node = declarator;
        }
        node.utf8_text(source.as_bytes()).unwrap_or("?").to_string()
    }

    fn is_decision(&self, node: Node) -> bool {
        match node.kind() {
            "if_statement"
            | "for_statement"
            | "while_statement"
            | "do_statement"
            | "conditional_expression"
            | "&&"
            | "||" => true,
            "case_statement" => node.child_by_field_name("value").is_some(),
            _ => false,
        }
    }

    fn is_nesting(&self, node: Node) -> bool {
        matches!(
            node.kind(),
            "if_statement"
                | "for_statement"
                | "while_statement"
                | "do_statement"
                | "switch_statement"
        )
    }

    fn is_else_if(&self, node: Node) -> bool {
        is_else_if(node) // the free function below; still used directly by cognitive until 5.4d
    }
}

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
