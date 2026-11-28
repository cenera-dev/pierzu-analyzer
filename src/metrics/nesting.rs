use super::FunctionMetric;
use crate::syntax::Syntax;
use tree_sitter::Node;

pub struct Nesting;

impl Nesting {
    pub const NAME: &str = "Nesting";
}

impl FunctionMetric for Nesting {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, syntax: &dyn Syntax, func: Node, _source: &str) -> usize {
        max_nesting_depth(syntax, func)
    }
}

pub fn max_nesting_depth(syntax: &dyn Syntax, node: Node) -> usize {
    max_depth(syntax, node, 0)
}

fn max_depth(syntax: &dyn Syntax, node: Node, depth: usize) -> usize {
    let depth = if syntax.is_nesting(node) && !syntax.is_else_if(node) {
        depth + 1
    } else {
        depth
    };

    let mut max = depth;
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        max = max.max(max_depth(syntax, child, depth));
    }
    max
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::{Language, parse, parse_c};

    fn depth_of(language: Language, src: &str) -> usize {
        let tree = parse(language, src);
        let func = tree.root_node().child(0).unwrap();
        assert!(language.syntax().is_function(func));
        max_nesting_depth(language.syntax(), func)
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
        assert_eq!(depth_of(Language::C, "int f(void) { return 1; }"), 0);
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
        assert_eq!(depth_of(Language::C, src), 3);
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
        assert_eq!(depth_of(Language::C, src), 2);
    }

    #[test]
    fn rust_blocks_nest_and_match_counts() {
        let src = r#"
fn f(x: i32) {
    for i in v {
        match x {
            1 => if a {},
            _ => {}
        }
    }
    if a {
    } else if b {
        loop {}
    }
}
"#;
        // for > match > if = 3; the else-if chain stays at 1, its loop is 2
        assert_eq!(depth_of(Language::Rust, src), 3);
    }

    #[test]
    fn rust_else_if_chain_is_flat() {
        let src = "fn f() { if a {} else if b {} else if c {} }";
        assert_eq!(depth_of(Language::Rust, src), 1);
    }
}
