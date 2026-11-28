use super::Syntax;
use super::parameters::parameters;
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
        node.kind() == "if_statement" && node.parent().is_some_and(|p| p.kind() == "else_clause")
    }

    fn boolean_operator(&self, node: Node) -> Option<&'static str> {
        if node.kind() != "binary_expression" {
            return None;
        }

        let op = node.child_by_field_name("operator")?.kind();
        match op {
            "&&" => Some("&&"),
            "||" => Some("||"),
            _ => None,
        }
    }

    fn increments_nesting(&self, node: Node) -> bool {
        // the ternary scores like an `if`, but isn't a nesting level for the Nesting metric
        self.is_nesting(node) || node.kind() == "conditional_expression"
    }

    fn is_jump(&self, node: Node) -> bool {
        node.kind() == "goto_statement"
    }

    fn is_comment(&self, node: Node) -> bool {
        node.kind() == "comment"
    }

    fn parameter_count(&self, func: Node, source: &str) -> usize {
        parameters(func, source).len()
    }

    fn is_plain_else(&self, node: Node) -> bool {
        node.kind() == "else_clause"
            && node
                .named_child(0)
                .is_some_and(|p| p.kind() != "if_statement")
    }
}
