//! One module per metric and the list of all metrics.

mod clones;
mod cognitive_complexity;
mod construct_walk;
mod coverage;
mod cyclomatic_complexity;
mod exact_clones;
mod fake_implementations;
mod file_length;
mod function_length;
mod lint_suppressions;
mod nesting_depth;
mod panicking_shortcuts;
mod parameter_count;
mod presence;
mod reimplemented_helpers;
mod renamed_clones;
mod skipped_tests;
mod stubs;
mod swallowed_errors;
mod test_support;
mod tests_without_assertions;
mod threshold;
mod unsafe_code;

pub use clones::block_counts;
pub use cognitive_complexity::Cognitive;
pub use coverage::Coverage;
pub use cyclomatic_complexity::Cyclomatic;
pub use exact_clones::ExactClones;
pub use fake_implementations::FakeImplementations;
pub use file_length::FileLength;
pub use function_length::FunctionLength;
pub use lint_suppressions::LintSuppressions;
pub use nesting_depth::NestingDepth;
pub use panicking_shortcuts::PanickingShortcuts;
pub use parameter_count::ParameterCount;
use pierzu_core::Metric;
pub use reimplemented_helpers::ReimplementedHelpers;
pub use renamed_clones::RenamedClones;
pub use skipped_tests::SkippedTests;
pub use stubs::Stubs;
pub use swallowed_errors::SwallowedErrors;
pub use tests_without_assertions::TestsWithoutAssertions;
pub use unsafe_code::UnsafeCode;

pub fn all() -> Vec<Box<dyn Metric>> {
    vec![
        Box::new(Cyclomatic),
        Box::new(Cognitive),
        Box::new(NestingDepth),
        Box::new(FunctionLength),
        Box::new(FileLength),
        Box::new(ParameterCount),
        Box::new(UnsafeCode),
        Box::new(LintSuppressions),
        Box::new(SkippedTests),
        Box::new(SwallowedErrors::default()),
        Box::new(ExactClones),
        Box::new(PanickingShortcuts),
        Box::new(RenamedClones),
        Box::new(Stubs),
        Box::new(FakeImplementations),
        Box::new(TestsWithoutAssertions),
        Box::new(ReimplementedHelpers),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_ids_are_distinct() {
        let metrics = all();
        assert_eq!(metrics.len(), 17);
        let mut ids: Vec<&str> = metrics.iter().map(|metric| metric.id()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), metrics.len());
    }

    #[test]
    fn every_metric_tells_how_to_fix_its_findings() {
        for metric in all() {
            let hint = metric.hint();
            assert!(
                hint.ends_with('.') && hint.len() > 20,
                "{}: {hint:?}",
                metric.id()
            );
        }
    }
}
