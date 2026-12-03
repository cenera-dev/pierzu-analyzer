//! Renamed clones: blocks with the same tokens once names and literals are replaced by what they are. A group
//! holding two or more exact copies is not reported, even with renamed members (conservative): exact clone
//! detection reports those copies. The bodies of a const and a non-const overload don't count as exact copies,
//! since exact clone detection skips them; a group needs a renamed member to be reported.

use crate::clones::{self, Comparison, Fragment, THRESHOLDS};
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Severity};
use pierzu_lang::Stream;
use std::collections::HashMap;

pub struct RenamedClones;

const RENAMED: Comparison = Comparison {
    stream: Stream::Normalized,
    what: "renamed clone",
    at_warn: Severity::Info,
};

impl Metric for RenamedClones {
    fn id(&self) -> &'static str {
        "renamed_clones"
    }

    fn hint(&self) -> &'static str {
        "Move the shared code into one function, with the parts that change as parameters."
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
        clones::report(self, ctx, RENAMED, |fragments, members| {
            is_renamed_group(fragments, members)
        })
    }
}

/// Whether the group has a renamed member and no two exact copies that exact clone detection reports (the bodies
/// of a const and a non-const overload are not reported there).
fn is_renamed_group(fragments: &[Fragment], members: &[usize]) -> bool {
    let mut copies: HashMap<&[u8; 20], Vec<usize>> = HashMap::new();
    for &member in members {
        copies
            .entry(fragments[member].hash(Stream::Exact))
            .or_default()
            .push(member);
    }
    copies.len() > 1
        && !copies
            .values()
            .any(|copies| copies.len() >= 2 && !clones::copies_const_overloads(fragments, copies))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExactClones;
    use crate::test_support::{CLONE_BLOCK, rust_findings};

    #[test]
    fn a_renamed_group_holding_exact_copies_is_not_reported() {
        let renamed = CLONE_BLOCK.replace("total", "sum");
        let source = format!(
            "fn f(values: &[i32]) {CLONE_BLOCK}\nfn g(values: &[i32]) {CLONE_BLOCK}\nfn h(values: &[i32]) {renamed}\n"
        );
        assert_eq!(rust_findings(ExactClones, &source).len(), 2);
        assert!(rust_findings(RenamedClones, &source).is_empty());
        let pair = format!("fn f(values: &[i32]) {CLONE_BLOCK}\nfn h(values: &[i32]) {renamed}\n");
        assert_eq!(rust_findings(RenamedClones, &pair).len(), 2);
    }

    #[test]
    fn a_renamed_group_is_an_info_and_an_exact_group_a_warning() {
        let renamed = CLONE_BLOCK.replace("total", "sum");
        let renamed_pair =
            format!("fn f(values: &[i32]) {CLONE_BLOCK}\nfn h(values: &[i32]) {renamed}\n");
        let exact_pair =
            format!("fn f(values: &[i32]) {CLONE_BLOCK}\nfn g(values: &[i32]) {CLONE_BLOCK}\n");
        let severities = |findings: Vec<Finding>| -> Vec<Severity> {
            findings.iter().map(Finding::severity).collect()
        };
        assert_eq!(
            severities(rust_findings(RenamedClones, &renamed_pair)),
            [Severity::Info; 2]
        );
        assert_eq!(
            severities(rust_findings(ExactClones, &exact_pair)),
            [Severity::Warning; 2]
        );
    }
}
