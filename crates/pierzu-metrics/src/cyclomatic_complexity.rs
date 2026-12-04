//! Cyclomatic complexity: 1 + the decision points of a function (closures and lambdas included, nested
//! functions and macro arguments excluded).

use crate::construct_walk::FunctionTree;
use crate::threshold;
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Thresholds};
use pierzu_lang::Syntax;
use tree_sitter::Node;

pub struct Cyclomatic;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 10.0,
    error: 20.0,
};

impl Metric for Cyclomatic {
    fn id(&self) -> &'static str {
        "cyclomatic_complexity"
    }

    fn hint(&self) -> &'static str {
        "Move a group of branches into its own function, or replace a long if/else chain with a table or a match."
    }

    fn version(&self) -> u32 {
        2
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
            ..MetricConfig::default()
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        threshold::per_function(
            self,
            ctx,
            "cyclomatic complexity",
            |language, file, unit| complexity(language.syntax(), &FunctionTree::of(file, unit)),
        )
    }
}

/// Walks the function's own code with its own stack, so deeply nested code can't overflow the thread's stack.
fn complexity(syntax: &dyn Syntax, function: &FunctionTree) -> usize {
    let mut total = 1;
    let mut pending = vec![(function.node, false)];
    let mut cursor = function.node.walk();
    while let Some((node, in_condition)) = pending.pop() {
        let condition = syntax.condition(node);
        for child in node.children(&mut cursor) {
            if !function.owns(syntax, child) {
                continue;
            }
            let child_in_condition =
                (in_condition || Some(child) == condition) && !computes_own_value(syntax, child);
            total += decisions(syntax, child, child_in_condition);
            pending.push((child, child_in_condition));
        }
    }
    total
}

/// A `&&` or `||` adds a path only where it decides a branch or loop: not when its value is stored, passed or
/// returned outside a condition.
fn decisions(syntax: &dyn Syntax, node: Node, in_condition: bool) -> usize {
    let operators = if in_condition {
        syntax.boolean_operators(node)
    } else {
        0
    };
    usize::from(syntax.is_conditional(node)) + operators
}

/// A closure or a block inside a condition computes a value of its own, so its operators don't decide the branch.
fn computes_own_value(syntax: &dyn Syntax, node: Node) -> bool {
    syntax.is_block(node) || syntax.is_closure(node)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{function_values, source_values};
    use pierzu_lang::Cpp;

    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        let cases = [
            ("negative/cyclomatic_complexity_below_warn.cpp", 9),
            ("negative/cyclomatic_complexity_not_counted.cpp", 9),
            ("negative/cyclomatic_complexity_below_warn.rs", 9),
            ("negative/cyclomatic_complexity_not_counted.rs", 9),
        ];
        for (fixture, expected) in cases {
            let found =
                function_values("cyclomatic_complexity", fixture, |language, file, unit| {
                    complexity(language.syntax(), &FunctionTree::of(file, unit))
                });
            assert_eq!(found.len(), 1, "{fixture}: {found:?}");
            assert_eq!(found[0].1, expected, "{fixture}");
        }
    }

    fn cpp_complexity(source: &str) -> usize {
        source_values(&Cpp, source, |language, file, unit| {
            complexity(language.syntax(), &FunctionTree::of(file, unit))
        })[0]
            .1
    }

    #[test]
    fn a_case_counts_for_the_switch_it_belongs_to_wherever_it_sits() {
        let nested = "int f(int a, int b) {\n\
                      switch (a) { default: switch (b) { case 1: return 1; } }\n\
                      return 0;\n}\n";
        assert_eq!(cpp_complexity(nested), 2);
        let in_a_block = "int f(int a) {\n\
                          switch (a) { { case 1: return 1; } }\n\
                          return 0;\n}\n";
        assert_eq!(cpp_complexity(in_a_block), 2);
    }

    #[test]
    fn an_operator_in_a_switch_or_an_update_expression_does_not_decide_a_branch() {
        let source = "int f(int a, bool b, bool c) {\n\
                      switch (b && c) { case true: return 1; default: break; }\n\
                      for (int i = 0; i < a; i++, b = b || c) {}\n\
                      return 0;\n}\n";
        assert_eq!(cpp_complexity(source), 3);
    }
}
