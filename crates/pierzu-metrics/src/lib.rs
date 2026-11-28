//! One module per metric and the list of all metrics.

mod clones;
mod cognitive_complexity;
mod construct_walk;
mod cyclomatic_complexity;
mod diff_size;
mod exact_clones;
mod file_length;
mod function_length;
mod lint_suppressions;
mod nesting_depth;
mod panicking_shortcuts;
mod parameter_count;
mod presence;
mod renamed_clones;
mod skipped_tests;
mod stubs;
mod swallowed_errors;
mod test_support;
mod threshold;
mod unsafe_code;

pub use cognitive_complexity::Cognitive;
pub use cyclomatic_complexity::Cyclomatic;
pub use diff_size::{DiffFiles, DiffLines};
pub use exact_clones::ExactClones;
pub use file_length::FileLength;
pub use function_length::FunctionLength;
pub use lint_suppressions::LintSuppressions;
pub use nesting_depth::NestingDepth;
pub use panicking_shortcuts::PanickingShortcuts;
pub use parameter_count::ParameterCount;
use pierzu_core::Metric;
pub use renamed_clones::RenamedClones;
pub use skipped_tests::SkippedTests;
pub use stubs::Stubs;
pub use swallowed_errors::SwallowedErrors;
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
        Box::new(DiffLines),
        Box::new(DiffFiles),
    ]
}
