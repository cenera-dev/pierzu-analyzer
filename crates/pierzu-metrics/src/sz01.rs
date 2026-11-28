//! Function length: the lines of code of a function from its first attribute or `template` line to its end,
//! closures and lambdas included, nested functions excluded.

use crate::threshold;
use pierzu_core::{AnalyzedFile, Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, Unit};
use pierzu_lang::{CodeLines, Language};
use std::ops::Range;

pub struct FunctionLength;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 50.0,
    error: 100.0,
};

impl Metric for FunctionLength {
    fn id(&self) -> &'static str {
        "SZ-01"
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
        threshold::per_function(self, ctx, "function length", length)
    }
}

fn length(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> usize {
    let lines = CodeLines::within(language, file.parsed(), unit.bytes.clone());
    lines.count(unit.bytes.clone(), &nested_functions(file, unit))
}

/// The functions inside `unit`: units are in source order (the file unit first, starting at 0), so they are the
/// ones right after it that start before it ends.
fn nested_functions(file: &AnalyzedFile, unit: &Unit) -> Vec<Range<usize>> {
    let units = file.units();
    let after = units.partition_point(|other| other.bytes.start <= unit.bytes.start);
    units[after..]
        .iter()
        .take_while(|other| other.bytes.start < unit.bytes.end)
        .map(|other| other.bytes.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::function_values;

    fn values(fixture: &str) -> Vec<(String, usize)> {
        function_values("SZ-01", fixture, length)
    }

    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        assert_eq!(
            values("negative/sz01_below_warn.rs"),
            [("sz01_below_warn::forty_nine".to_string(), 49)]
        );
        assert_eq!(
            values("negative/sz01_below_warn.cpp"),
            [("forty_nine".to_string(), 49)]
        );
        let nested = values("edge/sz01_edge_nested_fn_excluded.rs");
        assert!(
            nested.contains(&(
                "sz01_edge_nested_fn_excluded::outer::helper".to_string(),
                30
            )),
            "{nested:?}"
        );
    }
}
