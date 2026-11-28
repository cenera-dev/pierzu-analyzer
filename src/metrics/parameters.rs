use super::FunctionMetric;
use crate::syntax::Syntax;
use crate::syntax::parameters::parameters;
use tree_sitter::Node;
pub struct Parameters;

impl Parameters {
    pub const NAME: &str = "Params";
}

impl FunctionMetric for Parameters {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, _syntax: &dyn Syntax, func: Node, source: &str) -> usize {
        parameters(func, source).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::functions::find_functions;
    use crate::syntax::parse_c;

    #[test]
    fn count_paramenters_through_trait() {
        let src = r#"
int two(int a, char *b) { return a; }
"#;
        let tree = parse_c(src);
        let mut functions = Vec::new();
        find_functions(&CSyntax, tree.root_node(), src, &mut functions);
        assert_eq!(functions.len(), 1);

        let metric = Parameters;
        assert_eq!(metric.name(), "Params");
        assert_eq!(metric.measure(&CSyntax, functions[0].node, src), 2);
    }
}
