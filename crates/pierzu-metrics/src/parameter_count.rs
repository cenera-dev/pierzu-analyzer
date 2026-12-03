//! Parameter count: the parameters a caller passes to a function, without the receiver or template parameters.

use crate::threshold;
use pierzu_core::{AnalyzedFile, Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, Unit};
use pierzu_lang::Language;

pub struct ParameterCount;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 5.0,
    error: 7.0,
};

impl Metric for ParameterCount {
    fn id(&self) -> &'static str {
        "parameter_count"
    }

    fn hint(&self) -> &'static str {
        "Put the parameters that go together into one struct."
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
        threshold::per_function(self, ctx, "parameter count", count)
    }
}

fn count(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> usize {
    let source = file.parsed().source();
    language.syntax().parameters(file.node(unit), source).len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::function_values;

    fn counts(fixture: &str) -> Vec<usize> {
        function_values("parameter_count", fixture, count)
            .into_iter()
            .map(|(_, count)| count)
            .collect()
    }

    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        let cases: [(&str, &[usize]); 8] = [
            ("negative/parameter_count_below_warn.rs", &[4]),
            ("negative/parameter_count_below_warn.cpp", &[4]),
            ("negative/parameter_count_few_params.rs", &[0, 1]),
            (
                "edge/parameter_count_edge_self_not_counted.rs",
                &[4, 4, 4, 4, 4],
            ),
            ("edge/parameter_count_edge_this_not_counted.cpp", &[4]),
            (
                "edge/parameter_count_edge_template_params_not_counted.cpp",
                &[4],
            ),
            ("edge/parameter_count_edge_void_params.cpp", &[0]),
            ("edge/parameter_count_edge_closure_params.rs", &[0]),
        ];
        for (fixture, expected) in cases {
            assert_eq!(counts(fixture), expected, "{fixture}");
        }
    }
}
