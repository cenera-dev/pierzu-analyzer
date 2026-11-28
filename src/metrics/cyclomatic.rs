use super::FunctionMetric;
use crate::syntax::Syntax;
use tree_sitter::Node;

pub struct Cyclomatic;

impl Cyclomatic {
    pub const NAME: &str = "Cyclomatic";
}

impl FunctionMetric for Cyclomatic {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, syntax: &dyn Syntax, func: Node, _source: &str) -> usize {
        cyclomatic_complexity(syntax, func)
    }
}

pub fn cyclomatic_complexity(syntax: &dyn Syntax, func: Node) -> usize {
    1 + count_decision(syntax, func)
}

fn count_decision(syntax: &dyn Syntax, node: Node) -> usize {
    let mut count = if syntax.is_decision(node) { 1 } else { 0 };
    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        count += count_decision(syntax, child);
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::{Language, parse, parse_c};

    #[test]
    fn cyclomatic_through_the_trait() {
        let src = "int f(int a) { if (a) return 1; return 0; }";
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        let metric = Cyclomatic;
        assert_eq!(metric.name(), "Cyclomatic");
        assert_eq!(metric.measure(&CSyntax, func, src), 2);
    }

    fn complexity_of(language: Language, src: &str) -> usize {
        let tree = parse(language, src);
        let func = tree.root_node().child(0).unwrap();
        assert!(language.syntax().is_function(func));
        cyclomatic_complexity(language.syntax(), func)
    }

    #[test]
    fn straight_line_function_is_one() {
        assert_eq!(complexity_of(Language::C, "int f(void) { return 1; }"), 1);
    }

    #[test]
    fn counts_branches_loops_and_boolean_operators() {
        let src = r#"
int f(int a, int b) {
    if (a && b) {
        return 1;
    } else if (a || b) {
        return 2;
    }
    for (int i = 0; i < a; i++) {}
    while (a) { a--; }
    do { b--; } while (b);
    return a > b ? a : b;
}
"#;
        // 1 + if + && + else-if + || + for + while + do + ?: = 9
        assert_eq!(complexity_of(Language::C, src), 9);
    }

    #[test]
    fn counts_cases_but_not_default() {
        let src = r#"
int f(int x) {
    switch (x) {
        case 1: return 10;
        case 2: return 20;
        default: return 0;
    }
}
"#;
        assert_eq!(complexity_of(Language::C, src), 3);
    }

    #[test]
    fn straight_line_rust_function_is_one() {
        assert_eq!(complexity_of(Language::Rust, "fn f() {}"), 1);
    }

    #[test]
    fn counts_every_rust_decision_kind() {
        let src = r#"
fn f(x: Option<i32>, v: &[i32]) -> Result<i32, E> {
    if let Some(n) = x {
    } else if a && b {
    }
    while c || d {}
    for i in v {}
    loop {}
    match x {
        Some(n) if n > 0 => 1,
        Some(_) => 2,
        None => 3,
    };
    let y = g()?;
}
"#;
        // 1 + if let + else if + && + while + || + for + loop + 2 later arms + guard = 11
        assert_eq!(complexity_of(Language::Rust, src), 11);
    }

    #[test]
    fn comments_between_match_arms_do_not_hide_arms() {
        let src = r#"
fn f(s: S) {
    match s {
        // first
        A => 1,
        // second
        B => 2,
    };
}
"#;
        assert_eq!(complexity_of(Language::Rust, src), 2);
    }

    #[test]
    fn try_operator_is_not_a_decision_but_closure_branches_are() {
        let src = "fn f() -> R { let c = |x| if x { 1 } else { 2 }; g()?; }";
        assert_eq!(complexity_of(Language::Rust, src), 2);
    }
}
