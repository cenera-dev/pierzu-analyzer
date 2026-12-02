//! Renamed clones: blocks with the same tokens once names and literals are replaced by what they are. A group
//! holding two or more exact copies is not reported, even with renamed members (conservative): exact clone
//! detection reports those copies.

use crate::clones::{self, Comparison, Fragment, THRESHOLDS};
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope};
use pierzu_lang::Stream;

pub struct RenamedClones;

const RENAMED: Comparison = Comparison {
    stream: Stream::Normalized,
    what: "renamed clone",
};

impl Metric for RenamedClones {
    fn id(&self) -> &'static str {
        "renamed_clones"
    }

    fn hint(&self) -> &'static str {
        "Move the shared code into one function, with the parts that change as parameters."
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
        clones::report(self, ctx, RENAMED, |fragments, members| {
            !has_exact_copies(fragments, members)
        })
    }
}

/// Whether two of `members` are exact copies of each other.
fn has_exact_copies(fragments: &[Fragment], members: &[usize]) -> bool {
    let mut hashes: Vec<_> = members
        .iter()
        .map(|&member| fragments[member].hash(Stream::Exact))
        .collect();
    hashes.sort_unstable();
    hashes.windows(2).any(|pair| pair[0] == pair[1])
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
}
