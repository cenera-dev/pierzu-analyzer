//! Language-neutral models and engine: units, findings, the Metric trait, fingerprints, suppressions, the
//! baseline and the ratchet.

mod analyzed_file;
mod baseline;
mod code_region;
mod diff;
mod engine;
mod finding;
mod fingerprint;
mod health_score;
mod metric;
mod parsed_file;
mod ratchet;
mod repo_path;
mod suppression;
mod unit;

pub use analyzed_file::AnalyzedFile;
pub use baseline::{BASELINE_PATH, Baseline, BaselineEdit, BaselineEntry, BaselineError};
pub use code_region::CodeRegion;
pub use diff::{Diff, DiffFile};
pub use engine::{PARSE_ERROR, Registry, run_diff_metrics, run_metrics, sort_findings};
pub use finding::{Finding, FindingBasics, Location, Severity};
pub use fingerprint::{Occurrence, fingerprint};
pub use health_score::{BEST_SCORE, FileHealth, Health};
pub use metric::{Ctx, Metric, MetricConfig, Scope, TestCode, Thresholds};
pub use parsed_file::{ParsedFile, error_nodes};
pub use ratchet::{Change, Comparison, MetricVersionChange, Ratchet};
pub use repo_path::{RepoPath, RepoPathError};
pub use suppression::{
    BAD_SUPPRESSION, BAD_SUPPRESSION_VERSION, BUILT_IN_METRICS, MetricIds, SUPPRESSION_MARKER,
    Suppressed, SuppressionComment, apply_suppressions,
};
pub use unit::{Unit, UnitKind, mark_test_units, number_duplicate_names};
