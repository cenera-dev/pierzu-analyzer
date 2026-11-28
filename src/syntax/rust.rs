use super::Syntax;
use tree_sitter::Node;

pub struct RustSyntax;

impl Syntax for RustSyntax {
    fn is_function(&self, node: Node) -> bool {
        node.kind() == "function_item"
    }

    fn function_name(&self, func: Node, source: &str) -> String {
        func.child_by_field_name("name")
            .and_then(|n| n.utf8_text(source.as_bytes()).ok())
            .unwrap_or("?")
            .to_string()
    }

    fn is_decision(&self, node: Node) -> bool {
        match node.kind() {
            "if_expression" | "while_expression" | "for_expression" | "loop_expression" | "&&"
            | "||" => true,
            "match_arm" => is_later_arm(node),
            "match_pattern" => node.child_by_field_name("condition").is_some(), // arm guard
            _ => false,
        }
    }

    fn is_nesting(&self, node: Node) -> bool {
        matches!(
            node.kind(),
            "if_expression"
                | "while_expression"
                | "for_expression"
                | "loop_expression"
                | "match_expression"
        )
    }

    fn is_else_if(&self, node: Node) -> bool {
        node.kind() == "if_expression" && node.parent().is_some_and(|p| p.kind() == "else_clause")
    }

    fn is_plain_else(&self, node: Node) -> bool {
        node.kind() == "else_clause"
            && node
                .named_child(0)
                .is_some_and(|p| p.kind() != "if_expression")
    }

    fn increments_nesting(&self, node: Node) -> bool {
        self.is_nesting(node)
    }

    fn is_jump(&self, node: Node) -> bool {
        // `break 'outer` / `continue 'outer`: the label comes first, before any break value
        matches!(node.kind(), "break_expression" | "continue_expression")
            && node.named_child(0).is_some_and(|c| c.kind() == "label")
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

    fn is_comment(&self, node: Node) -> bool {
        // `///` doc comments are line_comments too
        matches!(node.kind(), "line_comment" | "block_comment")
    }

    fn parameter_count(&self, func: Node, _source: &str) -> usize {
        let Some(params) = func.child_by_field_name("parameters") else {
            return 0;
        };
        // only `parameter`: skips `self_parameter`, comments and attributes
        let mut cursor = params.walk();
        params
            .named_children(&mut cursor)
            .filter(|p| p.kind() == "parameter")
            .count()
    }
}

/// Every arm after the first is one more branch. Comments are named nodes too, so look at all earlier siblings.
fn is_later_arm(arm: Node) -> bool {
    let mut prev = arm.prev_named_sibling();
    while let Some(sibling) = prev {
        if sibling.kind() == "match_arm" {
            return true;
        }
        prev = sibling.prev_named_sibling();
    }
    false
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::syntax::functions::find_functions;
    use crate::syntax::{Language, parse};

    const SAMPLE: &str = r#"
fn add(a: i32, b: i32) -> i32 {
    a + b
}

struct Point;

impl Point {
    fn new() -> Self {
        Point
    }
}
"#;

    #[test]
    fn finds_free_functions_and_methods() {
        let tree = parse(Language::Rust, SAMPLE);
        let mut functions = Vec::new();
        find_functions(&RustSyntax, tree.root_node(), SAMPLE, &mut functions);

        let names: Vec<&str> = functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["add", "new"]);
        assert_eq!(functions[1].start_line, 9);
    }

    #[test]
    fn trait_signatures_are_not_functions() {
        let src = r#"
trait Shape {
    fn area(&self) -> u32;
}
"#;
        let tree = parse(Language::Rust, src);
        let mut functions = Vec::new();
        find_functions(&RustSyntax, tree.root_node(), src, &mut functions);

        assert!(functions.is_empty());
    }
}
