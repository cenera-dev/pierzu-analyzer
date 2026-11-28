//! Cyclomatic complexity: 1 + the decision points of a function (closures and lambdas included, nested
//! functions and macro arguments excluded).

use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, UnitKind};
use pierzu_lang::{Syntax, language_named, next_outside_subtree};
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
        let Some(language) = language_named(file.parsed().language()) else {
            return Vec::new();
        };
        if unit.kind != UnitKind::Function {
            return Vec::new();
        }
        let value = complexity(language.syntax(), file.node(unit)) as f64;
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

fn complexity(syntax: &dyn Syntax, function: Node) -> usize {
    let mut total = 1;
    let mut cursor = function.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let node = cursor.node();
        let opaque = syntax.is_opaque(node);
        if !opaque {
            total += decisions(syntax, node);
        }
        more =
            (!opaque && cursor.goto_first_child()) || next_outside_subtree(&mut cursor, function);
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
    use pierzu_lang::{language_for_path, parse_file};
    use std::path::Path;

    /// `(unit, complexity)` of every function in a CX-01 fixture, below threshold or not.
    fn values(fixture: &str) -> Vec<(String, usize)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/CX-01")
            .join(fixture);
        let language = language_for_path(&path).unwrap();
        let file = parse_file(&path).unwrap();
        let root = file.tree().root_node();
        language
            .extract_units(&file)
            .into_iter()
            .filter(|unit| unit.kind == UnitKind::Function)
            .map(|unit| {
                let node = root
                    .descendant_for_byte_range(unit.node_bytes.start, unit.node_bytes.end)
                    .unwrap();
                (unit.name, complexity(language.syntax(), node))
            })
            .collect()
    }

    /// Negative fixtures give no finding, so the harness can't see an undercount there; check their values.
    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        let cases = [
            ("negative/cx01_below_warn.cpp", 9),
            ("negative/cx01_not_counted.cpp", 9),
        ];
        for (fixture, expected) in cases {
            let found = values(fixture);
            assert_eq!(found.len(), 1, "{fixture}: {found:?}");
            assert_eq!(found[0].1, expected, "{fixture}");
        }
    }
}
