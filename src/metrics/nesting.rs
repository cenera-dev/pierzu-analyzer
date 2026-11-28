use super::FunctionMetric;
use crate::syntax::Syntax;
use crate::syntax::c::is_else_if;
use tree_sitter::Node;

pub struct Nesting;

impl Nesting {
    pub const NAME: &str = "Nesting";
}

impl FunctionMetric for Nesting {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, _syntax: &dyn Syntax, func: Node, _source: &str) -> usize {
        max_nesting_depth(func)
    }
}

pub fn max_nesting_depth(node: Node) -> usize {
    max_depth(node, 0)
}

fn is_nesting(node: Node) -> bool {
    matches!(
        node.kind(),
        "if_statement" | "for_statement" | "while_statement" | "do_statement" | "switch_statement"
    )
}

fn max_depth(node: Node, depth: usize) -> usize {
    let depth = if is_nesting(node) && !is_else_if(node) {
        depth + 1
    } else {
        depth
    };

    let mut max = depth;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        max = max.max(max_depth(child, depth));
    }
    max
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::parse_c;

    fn depth_of(src: &str) -> usize {
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");
        max_nesting_depth(func)
    }

    #[test]
    fn nested_blocks_through_trait() {
        let src = r#"
void f(int a) {
    for (int i = 0; i < a; i++) {
        if (i) {
            while (a) { a--; }
        }
    }
    if (a) {}
}
"#;
        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");

        let metric = Nesting;
        assert_eq!(metric.name(), "Nesting");
        assert_eq!(metric.measure(&CSyntax, func, src), 3);
    }

    #[test]
    fn flat_function_has_zero_depth() {
        assert_eq!(depth_of("int f(void) { return 1; }"), 0);
    }

    #[test]
    fn nested_blocks_add_depth() {
        let src = r#"
void f(int a) {
    for (int i = 0; i < a; i++) {
        if (i) {
            while (a) { a--; }
        }
    }
    if (a) {}
}
"#;
        assert_eq!(depth_of(src), 3);
    }

    #[test]
    fn else_if_chain_is_not_deeper() {
        let src = r#"
void f(int a) {
    if (a == 1) {
    } else if (a == 2) {
    } else if (a == 3) {
        if (a) {}
    } else {
    }
}
"#;
        assert_eq!(depth_of(src), 2);
    }
}
