//! Exact clones: blocks with the same tokens, whitespace and comments aside. The bodies of a const and a non-const
//! overload are not a group: C++ needs both, and the usual fix (one calls the other) needs a cast of its own.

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
        2
    }

    fn scope(&self) -> Scope {
        Scope::CrossFile
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
            ..MetricConfig::default()
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        clones::report(self, ctx, EXACT, |fragments, members| {
            !clones::copies_const_overloads(fragments, members)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{CLONE_BLOCK, cpp_findings, rust_findings};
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

    const CPP_BODY: &str = "{\n\
        int total = 0;\n\
        for (int value : values) {\n\
            total += value * 2 + 1;\n\
        }\n\
        if (total > 100 && total < 1000) {\n\
            total -= static_cast<int>(values.size());\n\
        }\n\
        return total;\n\
    }\n";

    #[test]
    fn the_same_function_copied_into_two_files_is_reported() {
        let copy =
            format!("#include <vector>\nint weigh(const std::vector<int>& values) {CPP_BODY}");
        let findings = cpp_findings(ExactClones, &[("a.cpp", &copy), ("b.cpp", &copy)]);
        assert_eq!(findings.len(), 2);
    }

    #[test]
    fn const_overloads_are_not_reported_but_overloads_with_other_parameters_are() {
        let overloads = |second: &str| {
            format!(
                "#include <vector>\nint weigh(const std::vector<int>& values) {CPP_BODY}\n\
                 int weigh({second}) {CPP_BODY}"
            )
        };
        let const_pair = overloads("std::vector<int>& values");
        assert!(cpp_findings(ExactClones, &[("a.cpp", &const_pair)]).is_empty());
        assert!(cpp_findings(crate::RenamedClones, &[("a.cpp", &const_pair)]).is_empty());
        let other_pair = overloads("const std::vector<int>& values, int unused");
        assert_eq!(
            cpp_findings(ExactClones, &[("a.cpp", &other_pair)]).len(),
            2
        );
    }

    #[test]
    fn the_blocks_inside_const_overloads_are_not_reported_either() {
        let body = format!("{{\n    if (!values.empty()) {CPP_BODY}    return 0;\n}}\n");
        let source = format!(
            "#include <vector>\nint weigh(const std::vector<int>& values) {body}\n\
             int weigh(std::vector<int>& values) {body}"
        );
        assert!(cpp_findings(ExactClones, &[("a.cpp", &source)]).is_empty());
    }

    #[test]
    fn a_renamed_copy_of_const_overloads_is_a_renamed_clone() {
        let renamed = CPP_BODY.replace("total", "sum");
        let source = format!(
            "#include <vector>\nint weigh(const std::vector<int>& values) {CPP_BODY}\n\
             int weigh(std::vector<int>& values) {CPP_BODY}\n\
             int measure(const std::vector<int>& values) {renamed}"
        );
        assert!(cpp_findings(ExactClones, &[("a.cpp", &source)]).is_empty());
        assert_eq!(
            cpp_findings(crate::RenamedClones, &[("a.cpp", &source)]).len(),
            3
        );
    }

    #[test]
    fn overloads_in_two_files_are_reported() {
        let header = "#include <vector>\n";
        let first = format!("{header}int weigh(const std::vector<int>& values) {CPP_BODY}");
        let second = format!("{header}int weigh(std::vector<int>& values) {CPP_BODY}");
        let findings = cpp_findings(ExactClones, &[("a.cpp", &first), ("b.cpp", &second)]);
        assert_eq!(findings.len(), 2);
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
