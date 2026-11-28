use super::FunctionMetric;
use crate::syntax::Syntax;
use tree_sitter::Node;

pub struct Parameters;

impl Parameters {
    pub const NAME: &str = "Params";
}

impl FunctionMetric for Parameters {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn measure(&self, syntax: &dyn Syntax, func: Node, source: &str) -> usize {
        syntax.parameter_count(func, source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::c::CSyntax;
    use crate::syntax::functions::find_functions;
    use crate::syntax::rust::RustSyntax;
    use crate::syntax::{Language, parse, parse_c};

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

    #[test]
    fn rust_self_receiver_is_not_a_parameter() {
        let src = r#"
fn none() {}
impl Counter {
    fn add(&mut self, step: usize, /* why */ times: u8) -> usize { 0 }
    fn get(&self) -> usize { 0 }
}
"#;
        let tree = parse(Language::Rust, src);
        let mut functions = Vec::new();
        find_functions(&RustSyntax, tree.root_node(), src, &mut functions);

        let metric = Parameters;
        let counts: Vec<usize> = functions
            .iter()
            .map(|f| metric.measure(&RustSyntax, f.node, src))
            .collect();
        assert_eq!(counts, [0, 2, 0]);
    }
}
