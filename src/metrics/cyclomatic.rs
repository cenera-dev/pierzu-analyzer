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
    use crate::syntax::parse_c;

    #[test]
    fn cyclomatic_through_the_trait() {
        let src = "int f(int a) { if (a) return 1; return 0; }";
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        let metric = Cyclomatic;
        assert_eq!(metric.name(), "Cyclomatic");
        assert_eq!(metric.measure(&CSyntax, func, src), 2);
    }

    fn complexity_of(src: &str) -> usize {
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");
        cyclomatic_complexity(&CSyntax, func)
    }

    #[test]
    fn straight_line_function_is_one() {
        assert_eq!(complexity_of("int f(void) { return 1; }"), 1);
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
        assert_eq!(complexity_of(src), 9);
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
        assert_eq!(complexity_of(src), 3);
    }
}
