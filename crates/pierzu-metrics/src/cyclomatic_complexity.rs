//! Cyclomatic complexity: 1 + the decision points of a function (closures and lambdas included, nested
//! functions and macro arguments excluded).

use crate::construct_walk::FunctionTree;
use crate::threshold;
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Thresholds};
use pierzu_lang::{Syntax, next_outside_subtree};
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
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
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

fn complexity(syntax: &dyn Syntax, function: &FunctionTree) -> usize {
    let mut total = 1;
    let mut cursor = function.node.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let node = cursor.node();
        let owned = function.owns(syntax, node);
        if owned {
            total += decisions(syntax, node);
        }
        more = (owned && cursor.goto_first_child())
            || next_outside_subtree(&mut cursor, function.node);
    }
    total
}

fn decisions(syntax: &dyn Syntax, node: Node) -> usize {
    usize::from(syntax.is_conditional(node))
        + syntax.extra_branches(node)
        + syntax.boolean_operators(node)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::function_values;

    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        let cases = [
            ("negative/cyclomatic_complexity_below_warn.cpp", 9),
            ("negative/cyclomatic_complexity_not_counted.cpp", 9),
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
}
