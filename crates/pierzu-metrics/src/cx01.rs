//! Cyclomatic complexity: 1 + the decision points of a function (closures and lambdas included, nested
//! functions and macro arguments excluded).

use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, UnitKind};
use tree_sitter::Node;

pub struct Cyclomatic;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 10.0,
    error: 20.0,
};

impl Metric for Cyclomatic {
    fn id(&self) -> &'static str {
        "CX-01"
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
        let (Some(file), Some(unit)) = (ctx.file, ctx.unit) else {
            return Vec::new();
        };
        let Some(rules) = rules_for(file.parsed().language()) else {
            return Vec::new();
        };
        if unit.kind != UnitKind::Function {
            return Vec::new();
        }
        let value = complexity(rules, file.node(unit)) as f64;
        let Some((severity, threshold)) = ctx.config.thresholds.and_then(|t| t.classify(value))
        else {
            return Vec::new();
        };
        vec![Finding::measured(
            self.id(),
            self.version(),
            file.location(unit),
            "",
            value,
            Some(threshold),
            severity,
            format!("cyclomatic complexity {value} (threshold {threshold})"),
        )]
    }
}

struct Rules {
    /// Nodes whose content belongs to another unit or is opaque (macros).
    opaque: &'static [&'static str],
    decisions: fn(Node) -> usize,
}

fn rules_for(language: &str) -> Option<&'static Rules> {
    match language {
        "rust" => Some(&RUST),
        "cpp" => Some(&CPP),
        _ => None,
    }
}

/// One cursor walks the function depth-first: no recursion, no allocation per node.
fn complexity(rules: &Rules, function: Node) -> usize {
    let mut total = 1;
    let mut cursor = function.walk();
    if !cursor.goto_first_child() {
        return total;
    }
    loop {
        let node = cursor.node();
        if !rules.opaque.contains(&node.kind()) {
            total += (rules.decisions)(node);
            if cursor.goto_first_child() {
                continue;
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() || cursor.node() == function {
                return total;
            }
        }
    }
}

fn is_boolean_operator(node: Node, operators: &[&str]) -> bool {
    node.child_by_field_name("operator")
        .is_some_and(|op| operators.contains(&op.kind()))
}

static RUST: Rules = Rules {
    opaque: &["function_item", "macro_invocation"],
    decisions: rust_decisions,
};

fn rust_decisions(node: Node) -> usize {
    match node.kind() {
        "if_expression" | "while_expression" | "for_expression" => 1,
        "match_block" => node
            .named_children(&mut node.walk())
            .filter(|c| c.kind() == "match_arm")
            .count()
            .saturating_sub(1),
        "match_pattern" => usize::from(node.child_by_field_name("condition").is_some()),
        "let_declaration" => usize::from(node.child_by_field_name("alternative").is_some()),
        "binary_expression" => usize::from(is_boolean_operator(node, &["&&", "||"])),
        "let_chain" => node
            .children(&mut node.walk())
            .filter(|c| c.kind() == "&&")
            .count(),
        _ => 0,
    }
}

static CPP: Rules = Rules {
    opaque: &["function_definition"],
    decisions: cpp_decisions,
};

fn cpp_decisions(node: Node) -> usize {
    match node.kind() {
        "if_statement"
        | "for_statement"
        | "for_range_loop"
        | "while_statement"
        | "do_statement"
        | "conditional_expression"
        | "catch_clause" => 1,
        "case_statement" => usize::from(node.child_by_field_name("value").is_some()),
        "binary_expression" => usize::from(is_boolean_operator(node, &["&&", "||", "and", "or"])),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pierzu_lang::parse_file;
    use std::path::Path;

    /// `(name line, complexity)` of every C++ function definition in a CX-01 fixture. The fixture harness can't
    /// check C++ until C++ function units are extracted, so the counting rules are checked here directly.
    fn cpp_functions(fixture: &str) -> Vec<(usize, usize)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/CX-01")
            .join(fixture);
        let file = parse_file(&path).unwrap();
        assert!(!file.has_parse_errors(), "{fixture}");
        let mut found = Vec::new();
        let mut stack = vec![file.tree().root_node()];
        while let Some(node) = stack.pop() {
            if node.kind() == "function_definition" {
                let declarator = node.child_by_field_name("declarator").unwrap();
                found.push((declarator.start_position().row + 1, complexity(&CPP, node)));
            }
            stack.extend(node.children(&mut node.walk()));
        }
        found.sort_unstable();
        found
    }

    #[test]
    fn cpp_counting_rules_match_the_fixtures() {
        let cases = [
            ("positive/cx01_at_warn.cpp", 3, 10),
            ("positive/cx01_above_warn.cpp", 8, 13),
            ("positive/cx01_at_error.cpp", 7, 20),
            ("positive/cx01_above_error.cpp", 3, 22),
            ("positive/cx01_lambda_counts.cpp", 6, 10),
            ("edge/cx01_edge_default_case.cpp", 3, 10),
            ("edge/cx01_edge_alt_operators.cpp", 3, 10),
            ("edge/cx01_edge_if_constexpr.cpp", 4, 10),
            ("negative/cx01_below_warn.cpp", 3, 9),
            ("negative/cx01_not_counted.cpp", 6, 9),
        ];
        for (fixture, line, value) in cases {
            assert_eq!(cpp_functions(fixture), [(line, value)], "{fixture}");
        }
    }
}
