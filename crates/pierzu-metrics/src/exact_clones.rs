//! Exact clones: blocks with the same tokens, whitespace and comments aside.

use crate::clones::{self, Comparison, THRESHOLDS};
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Severity};
use pierzu_lang::Stream;

pub struct ExactClones;

const EXACT: Comparison = Comparison {
    stream: Stream::Exact,
    what: "exact clone",
    at_warn: Severity::Warning,
};

impl Metric for ExactClones {
    fn id(&self) -> &'static str {
        "exact_clones"
    }

    fn hint(&self) -> &'static str {
        "Move the shared code into one function and call it from each place."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::CrossFile
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        clones::report(self, ctx, EXACT, |_, _| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{CLONE_BLOCK, rust_findings};
    use std::collections::HashSet;

    #[test]
    fn copies_repeated_inside_one_outer_clone_are_reported_with_their_own_fingerprints() {
        let function = |name| {
            format!("fn {name}(values: &[i32]) {{\n    {CLONE_BLOCK}\n    {CLONE_BLOCK}\n}}\n")
        };
        let findings = rust_findings(ExactClones, &(function("f") + &function("g")));
        let values: Vec<(&str, usize, f64)> = findings
            .iter()
            .map(|finding| (finding.unit(), finding.line(), finding.value()))
            .collect();
        assert_eq!(
            values,
            [
                ("a::f", 1, 2.0),
                ("a::f", 2, 4.0),
                ("a::f", 12, 4.0),
                ("a::g", 23, 2.0),
                ("a::g", 24, 4.0),
                ("a::g", 34, 4.0),
            ]
        );
        let fingerprints: HashSet<&str> = findings.iter().map(Finding::fingerprint).collect();
        assert_eq!(fingerprints.len(), findings.len());
    }

    #[test]
    fn the_message_lists_the_other_members() {
        let source =
            format!("fn f(values: &[i32]) {CLONE_BLOCK}\nfn g(values: &[i32]) {CLONE_BLOCK}\n");
        let findings = rust_findings(ExactClones, &source);
        let messages: Vec<&str> = findings.iter().map(Finding::message).collect();
        assert_eq!(
            messages,
            [
                "exact clone of a.rs:11 a::g; group size 2 (threshold 2)",
                "exact clone of a.rs:1 a::f; group size 2 (threshold 2)",
            ]
        );
    }
}
