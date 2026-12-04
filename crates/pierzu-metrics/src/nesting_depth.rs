//! Nesting depth: how many control-flow bodies the deepest code of a function sits in. The function body is
//! depth 0; an `else if` is a sibling of its `if`, not nested in it.

use crate::construct_walk::{FunctionTree, walk_nesting};
use crate::threshold;
use pierzu_core::{AnalyzedFile, Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, Unit};
use pierzu_lang::{ConstructKind, Language};

pub struct NestingDepth;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 4.0,
    error: 6.0,
};

impl Metric for NestingDepth {
    fn id(&self) -> &'static str {
        "nesting_depth"
    }

    fn hint(&self) -> &'static str {
        "Return early for the special cases, or move the inner block into its own function."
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
            ..MetricConfig::default()
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        threshold::per_function_at(self, ctx, "nesting depth", deepest)
    }
}

/// The maximum depth and the line of the first construct whose body reaches it (the name line when nothing
/// nests).
fn deepest(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> (usize, usize) {
    let (mut max, mut line) = (0, unit.name_line);
    let function = FunctionTree::of(file, unit);
    walk_nesting(language.syntax(), &function, nests, |visited| {
        let Some(construct) = &visited.construct else {
            return;
        };
        let depth = visited.level + 1;
        if nests(construct.kind) && !construct.bodies.is_empty() && depth > max {
            (max, line) = (depth, visited.node.start_position().row + 1);
        }
    });
    (max, line)
}

fn nests(kind: ConstructKind) -> bool {
    match kind {
        ConstructKind::If
        | ConstructKind::ElseIf
        | ConstructKind::Else
        | ConstructKind::Switch
        | ConstructKind::Loop
        | ConstructKind::Try
        | ConstructKind::Catch
        | ConstructKind::Closure
        | ConstructKind::MarkedBlock => true,
        ConstructKind::LetElse | ConstructKind::Ternary => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{function_values, source_values};
    use pierzu_lang::{Cpp, Rust};

    fn depth(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> usize {
        deepest(language, file, unit).0
    }

    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        let cases: [(&str, &[(&str, usize)]); 6] = [
            (
                "negative/nesting_depth_below_warn.rs",
                &[("nesting_depth_below_warn::sum_pos", 3)],
            ),
            ("negative/nesting_depth_below_warn.cpp", &[("sum_pos", 3)]),
            (
                "negative/nesting_depth_else_if_chain.rs",
                &[("nesting_depth_else_if_chain::label", 3)],
            ),
            ("negative/nesting_depth_else_if_chain.cpp", &[("label", 3)]),
            ("negative/nesting_depth_plain_blocks.cpp", &[("total", 3)]),
            (
                "negative/nesting_depth_not_counted.rs",
                &[
                    ("nesting_depth_not_counted::outer", 2),
                    ("nesting_depth_not_counted::outer::inner", 3),
                ],
            ),
        ];
        for (fixture, expected) in cases {
            let found = function_values("nesting_depth", fixture, depth);
            let expected: Vec<_> = expected
                .iter()
                .map(|(unit, value)| (unit.to_string(), *value))
                .collect();
            assert_eq!(found, expected, "{fixture}");
        }
    }

    #[test]
    fn let_else_and_ternaries_do_not_nest() {
        assert_eq!(
            source_values(
                &Rust,
                "fn f() { let Some(a) = b else { if c {} return }; }",
                depth
            ),
            [("a::f".to_string(), 1)]
        );
        assert_eq!(
            source_values(
                &Cpp,
                "int f() { return a ? [] { if (b) {} return 1; }() : 0; }",
                depth
            ),
            [("f".to_string(), 2)]
        );
    }

    #[test]
    fn marked_blocks_and_try_nest_but_a_function_try_block_does_not() {
        assert_eq!(
            source_values(&Rust, "fn f() { unsafe { async { if a {} }; } }", depth),
            [("a::f".to_string(), 3)]
        );
        assert_eq!(
            source_values(&Cpp, "void f() { try { if (a) {} } catch (...) {} }", depth),
            [("f".to_string(), 2)]
        );
        assert_eq!(
            source_values(&Cpp, "void f() try { if (a) {} } catch (...) {}", depth),
            [("f".to_string(), 1)]
        );
    }

    #[test]
    fn the_finding_points_at_the_first_deepest_construct() {
        let line = |language: &dyn Language, file: &AnalyzedFile, unit: &Unit| {
            deepest(language, file, unit).1
        };
        let source =
            "fn f() {\n    if a {\n        while b {}\n    }\n    loop { for x in y {} }\n}\n";
        assert_eq!(
            source_values(&Rust, source, line),
            [("a::f".to_string(), 3)]
        );
        assert_eq!(
            source_values(&Rust, "fn f() {}", line),
            [("a::f".to_string(), 1)]
        );
    }

    #[test]
    fn an_else_body_is_as_deep_as_its_if_body() {
        assert_eq!(
            source_values(&Rust, "fn f() { if a {} else { while b {} } }", depth),
            [("a::f".to_string(), 2)]
        );
    }
}
