use super::FunctionMetric;
use crate::syntax::Syntax;
use crate::syntax::c::{has_operator, is_else_if, is_plain_else};
use tree_sitter::Node;

pub struct Cognitive;

impl Cognitive {
    pub const NAME: &str = "Cognitive";
}

impl FunctionMetric for Cognitive {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, _syntax: &dyn Syntax, func: Node, _source: &str) -> usize {
        cognitive_complexity(func)
    }
}

pub fn cognitive_complexity(func: Node) -> usize {
    cognitive(func, 0)
}

fn starts_bool_sequence(node: Node) -> bool {
    for op in ["&&", "||"] {
        if has_operator(node, op) {
            return !node.parent().is_some_and(|p| has_operator(p, op));
        }
    }
    false
}

fn cognitive(node: Node, nesting: usize) -> usize {
    let mut score = 0;
    let mut child_nesting = nesting;

    match node.kind() {
        "if_statement" if is_else_if(node) => score += 1,
        "if_statement"
        | "for_statement"
        | "while_statement"
        | "do_statement"
        | "switch_statement"
        | "conditional_expression" => {
            score += 1 + child_nesting;
            child_nesting = nesting + 1;
        }
        "else_clause" if is_plain_else(node) => score += 1,
        "goto_statement" => score += 1,
        _ if starts_bool_sequence(node) => score += 1,
        _ => {}
    }

    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        score += cognitive(child, child_nesting);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::parse_c;

    fn cognitive_of(src: &str) -> usize {
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();

        assert_eq!(func.kind(), "function_definition");
        cognitive_complexity(func)
    }

    #[test]
    fn cognitive_through_the_trait() {
        let src = r#"
void f(int a) {
    for (int i = 0; i < a; i++) {
        if (i) {
            while (a) { a--; }
        }
    }
}
"#;
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        let metric: Cognitive = Cognitive;
        assert_eq!(metric.name(), "Cognitive");
        assert_eq!(metric.measure(&CSyntax, func, src), 6);
    }

    #[test]
    fn cognitive_nesting_costs_more() {
        let src = r#"
void f(int a) {
    for (int i = 0; i < a; i++) {
        if (i) {
            while (a) { a--; }
        }
    }
}
"#;
        // for: 1 + 0, if: 1 + 1, while: 1 + 2
        assert_eq!(cognitive_of(src), 6);
    }

    #[test]
    fn cognitive_switch_counts_once() {
        let src = r#"
int f(int x) {
    switch (x) {
        case 1: return 10;
        case 2: return 20;
        default: return 0;
    }
}
"#;
        assert_eq!(cognitive_of(src), 1);
    }

    #[test]
    fn cognitive_else_if_chain_is_flat() {
        let src = r#"
void f(int a) {
    if (a == 1) {
    } else if (a == 2) {
    } else if (a == 3) {
        if (a) {}
    }
}
"#;
        // if: 1, else if: 1, else if: 1, nested if: 1 + 1
        assert_eq!(cognitive_of(src), 5);
    }

    #[test]
    fn cognitive_plain_else_and_goto() {
        let src = r#"
void f(int a) {
    if (a) {
        goto done;
    } else {
        a = 1;
    }
done:
    return;
}
"#;
        // if: 1, goto: 1, else: 1
        assert_eq!(cognitive_of(src), 3);
    }

    #[test]
    fn cognitive_boolean_sequences() {
        assert_eq!(
            cognitive_of("int f(int a, int b, int c) { return a && b && c; }"),
            1
        );
        assert_eq!(
            cognitive_of("int f(int a, int b, int c) { return a && b || c; }"),
            2
        );
        assert_eq!(
            cognitive_of("int f(int a, int b, int c) { return a || b && c; }"),
            2
        );
    }
}
