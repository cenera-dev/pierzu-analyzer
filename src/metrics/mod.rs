pub mod cognitive;
pub mod cyclomatic;
pub mod lines;
pub mod nesting;

use tree_sitter::Node;

pub trait FunctionMetric {
    fn name(&self) -> &'static str;
    fn measure(&self, func: Node, source: &str) -> usize;
}
