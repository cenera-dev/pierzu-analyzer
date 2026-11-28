//! The interface every metric implements, and what the engine hands it.

use crate::{AnalyzedFile, Diff, Finding, Severity, Unit};

/// What a metric runs on. The engine calls `PerUnit` metrics once per unit, the file unit included (a metric
/// for functions only checks `unit.kind`), and `PerFile` metrics once per file, in parallel; `CrossFile` metrics
/// run once per analysis, after them. `PerDiff` metrics run on a change, through
/// [`run_diff_metrics`](crate::run_diff_metrics).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    PerUnit,
    PerFile,
    CrossFile,
    PerDiff,
}

/// Which code a metric reads (spec §1.4: test code is left out unless the metric says otherwise).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TestCode {
    #[default]
    Exclude,
    Include,
    Only,
}

impl TestCode {
    pub fn accepts(self, is_test: bool) -> bool {
        match self {
            Self::Exclude => !is_test,
            Self::Include => true,
            Self::Only => is_test,
        }
    }
}

pub trait Metric: Send + Sync {
    /// The spec's metric ID, e.g. `"CX-01"`.
    fn id(&self) -> &'static str;
    /// Bumped when the counting rules change, so the ratchet can tell old values from new ones.
    fn version(&self) -> u32;
    fn scope(&self) -> Scope;
    /// `PerUnit`: which units the engine hands the metric. `PerFile`: `Exclude` skips test files, `Only` runs
    /// on files holding test code and keeps only the findings on its lines (see
    /// [`AnalyzedFile::is_test_line`]). A parse error anywhere in a file still turns off its `PerFile` metrics,
    /// whatever they read. `CrossFile` metrics check it themselves.
    fn test_code(&self) -> TestCode {
        TestCode::Exclude
    }
    /// Used when no configuration file overrides it.
    fn default_config(&self) -> MetricConfig {
        MetricConfig::default()
    }
    fn run(&self, ctx: &Ctx) -> Vec<Finding>;
}

/// The input of one metric run. `file` is set for `PerUnit` and `PerFile`, `unit` for `PerUnit` only, `diff` for
/// `PerDiff` only.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    pub file: Option<&'a AnalyzedFile>,
    pub unit: Option<&'a Unit>,
    pub all_files: &'a [AnalyzedFile],
    pub diff: Option<&'a Diff>,
    pub config: &'a MetricConfig,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetricConfig {
    /// Value metrics only.
    pub thresholds: Option<Thresholds>,
}

/// A value at or above `warn` is a Warning, at or above `error` an Error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub warn: f64,
    pub error: f64,
}

impl Thresholds {
    /// The severity of `value` and the threshold it reached, or `None` below `warn`.
    pub fn classify(&self, value: f64) -> Option<(Severity, f64)> {
        if value >= self.error {
            Some((Severity::Error, self.error))
        } else if value >= self.warn {
            Some((Severity::Warning, self.warn))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_are_inclusive() {
        let thresholds = Thresholds {
            warn: 10.0,
            error: 20.0,
        };
        assert_eq!(thresholds.classify(9.0), None);
        assert_eq!(thresholds.classify(10.0), Some((Severity::Warning, 10.0)));
        assert_eq!(thresholds.classify(19.0), Some((Severity::Warning, 10.0)));
        assert_eq!(thresholds.classify(20.0), Some((Severity::Error, 20.0)));
        assert_eq!(thresholds.classify(25.0), Some((Severity::Error, 20.0)));
    }
}
