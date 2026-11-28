use super::FunctionMetric;
use crate::syntax::Syntax;
use tree_sitter::Node;

pub struct Cognitive;

impl Cognitive {
    pub const NAME: &str = "Cognitive";
}

impl FunctionMetric for Cognitive {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, syntax: &dyn Syntax, func: Node, _source: &str) -> usize {
        cognitive_complexity(syntax, func)
    }
}

pub fn cognitive_complexity(syntax: &dyn Syntax, func: Node) -> usize {
    cognitive(syntax, func, 0)
}

/// A sequence of like operators (`a && b && c`) counts once; it starts where the parent isn't the same operator.
fn starts_bool_sequence(syntax: &dyn Syntax, node: Node) -> bool {
    match syntax.boolean_operator(node) {
        Some(op) => node.parent().and_then(|p| syntax.boolean_operator(p)) != Some(op),
        None => false,
    }
}

fn cognitive(syntax: &dyn Syntax, node: Node, nesting: usize) -> usize {
    let mut score = 0;
    let mut child_nesting = nesting;

    // `else if` first: it is also an `if`, but gets no nesting penalty
    if syntax.is_else_if(node) {
        score += 1;
    } else if syntax.increments_nesting(node) {
        score += 1 + nesting;
        child_nesting = nesting + 1;
    } else if syntax.is_plain_else(node)
        || syntax.is_jump(node)
        || starts_bool_sequence(syntax, node)
    {
        score += 1;
    }

    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        score += cognitive(syntax, child, child_nesting);
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::{Language, parse, parse_c};

    fn cognitive_of(language: Language, src: &str) -> usize {
        let tree = parse(language, src);
        let func = tree.root_node().child(0).unwrap();
        assert!(language.syntax().is_function(func));
        cognitive_complexity(language.syntax(), func)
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
        assert_eq!(cognitive_of(Language::C, src), 6);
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
        assert_eq!(cognitive_of(Language::C, src), 1);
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
        assert_eq!(cognitive_of(Language::C, src), 5);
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
        assert_eq!(cognitive_of(Language::C, src), 3);
    }

    #[test]
    fn cognitive_boolean_sequences() {
        let c = Language::C;
        assert_eq!(
            cognitive_of(c, "int f(int a, int b, int c) { return a && b && c; }"),
            1
        );
        assert_eq!(
            cognitive_of(c, "int f(int a, int b, int c) { return a && b || c; }"),
            2
        );
        assert_eq!(
            cognitive_of(c, "int f(int a, int b, int c) { return a || b && c; }"),
            2
        );
    }

    #[test]
    fn cognitive_counts_every_rust_structure() {
        let src = r#"
fn f(x: i32) {
    'outer: for i in v {
        if a && b || c {
            break 'outer;
        } else if d {
        } else {
            continue;
        }
    }
}
"#;
        // for 1 + if 2 + && 1 + || 1 + break 'outer 1 + else if 1 + else 1 = 8
        assert_eq!(cognitive_of(Language::Rust, src), 8);
    }

    #[test]
    fn cognitive_rust_match_counts_once() {
        let src = "fn f() { match x { 1 => {}, 2 => {}, _ => {} } }";
        assert_eq!(cognitive_of(Language::Rust, src), 1);
    }

    #[test]
    fn cognitive_plain_break_is_not_a_jump() {
        assert_eq!(
            cognitive_of(Language::Rust, "fn f() { loop { break; } }"),
            1
        );
    }
}
