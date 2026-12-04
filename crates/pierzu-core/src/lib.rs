//! Language-neutral models and engine: units, findings, the Metric trait, fingerprints, suppressions.

mod analyzed_file;
mod code_region;
mod comparison;
mod engine;
mod finding;
mod fingerprint;
mod health_score;
mod lint_suppression;
mod metric;
mod one_line;
mod parsed_file;
mod repo_path;
mod run_cache;
mod skipped_test;
mod suppression;
mod suppression_comment;
mod unit;

pub use analyzed_file::AnalyzedFile;
pub use code_region::CodeRegion;
pub use comparison::{
    Assertion, BlockCounts, CodeWords, ComparedCode, FileTests, MadeTestCode, Mark, MarkKind,
    Regression, Status, TestAssertions, WeakenedTest, Weakening, became_test_code, compare,
    compare_shown, needs_human, new_functions, production_code_words, shared_parts, weakened_tests,
};
pub use engine::{Registry, run_metrics, run_metrics_with_base};
pub use finding::{Finding, FindingBasics, Location, PARSE_ERROR, Severity};
pub use fingerprint::{Occurrence, fingerprint};
pub use health_score::{BEST_SCORE, FileHealth, Health};
pub use lint_suppression::{LintSuppression, SuppressionKind};
pub use metric::{Ctx, Metric, MetricConfig, Scope, TestCode, Thresholds};
pub use one_line::one_line;
pub use parsed_file::{BlankedCode, ParsedFile, error_nodes};
pub use repo_path::{RepoPath, RepoPathError};
pub use run_cache::RunCache;
pub use skipped_test::{Skip, SkippedTest};
pub use suppression::{BUILT_IN_METRICS, MetricIds, Suppressed, apply_suppressions};
pub use suppression_comment::{SUPPRESSION_MARKER, SuppressionComment};
pub use unit::{Unit, UnitKind, mark_test_units, number_duplicate_names, without_number};
