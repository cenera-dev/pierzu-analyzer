//! Function length: the lines of code of a function from its first attribute or `template` line to its end,
//! closures and lambdas included, nested functions excluded.

use crate::threshold;
use pierzu_core::{AnalyzedFile, Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, Unit};
use pierzu_lang::{CodeLines, Language};

pub struct FunctionLength;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 50.0,
    error: 100.0,
};

impl Metric for FunctionLength {
    fn id(&self) -> &'static str {
        "function_length"
    }

    fn hint(&self) -> &'static str {
        "Split the function into smaller functions that do one task each."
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

    fn measures_around_errors(&self) -> bool {
        true
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        threshold::per_function(self, ctx, "function length", length)
    }
}

fn length(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> usize {
    let code = file.code_of(unit);
    CodeLines::within(language, file.parsed(), code.span().clone()).count(&code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::function_values;

    fn values(fixture: &str) -> Vec<(String, usize)> {
        function_values("function_length", fixture, length)
    }

    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        assert_eq!(
            values("negative/function_length_below_warn.rs"),
            [("function_length_below_warn::forty_nine".to_string(), 49)]
        );
        assert_eq!(
            values("negative/function_length_below_warn.cpp"),
            [("forty_nine".to_string(), 49)]
        );
        let nested = values("edge/function_length_edge_nested_fn_excluded.rs");
        assert!(
            nested.contains(&(
                "function_length_edge_nested_fn_excluded::outer::helper".to_string(),
                30
            )),
            "{nested:?}"
        );
    }
}
