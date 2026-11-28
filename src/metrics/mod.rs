pub mod cognitive;
pub mod cyclomatic;
pub mod lines;
pub mod nesting;
pub mod parameters;

use crate::syntax::Syntax;
use tree_sitter::Node;

pub trait FunctionMetric {
    fn name(&self) -> &'static str;
    fn measure(&self, syntax: &dyn Syntax, func: Node, source: &str) -> usize;
}

pub fn all_metrics() -> Vec<Box<dyn FunctionMetric>> {
    vec![
        Box::new(cognitive::Cognitive),
        Box::new(cyclomatic::Cyclomatic),
        Box::new(nesting::Nesting),
        Box::new(parameters::Parameters),
        Box::new(lines::CodeLines),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::parse_c;

    #[test]
    fn all_metrics_in_table_order() {
        let names: Vec<&str> = all_metrics().iter().map(|m| m.name()).collect();
        assert_eq!(
            names,
            ["Cognitive", "Cyclomatic", "Nesting", "Params", "Lines"]
        );
    }

    #[test]
    fn measure_through_the_list() {
        let src = "int f(int a, int b) {\n    if (a && b) {\n        return 1;\n    }\n    return 0;\n}\n";

        let tree = parse_c(src);
        let func = tree.root_node().child(0).unwrap();
        assert_eq!(func.kind(), "function_definition");

        let results: Vec<usize> = all_metrics()
            .iter()
            .map(|m| m.measure(&CSyntax, func, src))
            .collect();
        assert_eq!(results, [2, 3, 1, 2, 6]);
    }
}
