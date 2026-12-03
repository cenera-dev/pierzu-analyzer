//! The interface every metric implements, and what the engine hands it.

use crate::{AnalyzedFile, Finding, RunCache, Severity, Unit};

/// What a metric runs on. The engine calls `PerUnit` metrics once per unit, the file unit included (a metric
/// for functions only checks `unit.kind`), and `PerFile` metrics once per file, in parallel; `CrossFile` metrics
/// run once per analysis, after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    PerUnit,
    PerFile,
    CrossFile,
}

/// Which code a metric reads.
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
    /// The name that configuration, suppressions and reports use, e.g. `"cyclomatic_complexity"`.
    fn id(&self) -> &'static str;
    /// One concrete way to fix a finding, for the person or agent that reads the report.
    fn hint(&self) -> &'static str;
    /// Bumped when the counting rules change, so a reader of reports can tell old values from new ones.
    fn version(&self) -> u32;
    fn scope(&self) -> Scope;
    /// `PerUnit`: which units the engine hands the metric. `PerFile`: `Exclude` skips test files, `Only` runs
    /// on files holding test code and keeps only the findings on its lines (see
    /// [`AnalyzedFile::is_test_line`]). `CrossFile` metrics check it themselves.
    fn test_code(&self) -> TestCode {
        TestCode::Exclude
    }
    /// Whether it can measure code with a parse error, leaving out what the error touches. The engine runs any other
    /// metric on readable units only.
    fn measures_around_errors(&self) -> bool {
        false
    }
    /// Used when no configuration file overrides it.
    fn default_config(&self) -> MetricConfig {
        MetricConfig::default()
    }
    /// Whether it reports only what a change adds to its base: without a base it finds nothing, so a suppression of it is
    /// never unused.
    fn reads_the_base(&self) -> bool {
        false
    }
    fn run(&self, ctx: &Ctx) -> Vec<Finding>;
}

/// The input of one metric run. `file` is set for `PerUnit` and `PerFile`, `unit` for `PerUnit` only, `base_files` for
/// `CrossFile` only and only when a change is compared with its base.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    pub file: Option<&'a AnalyzedFile>,
    pub unit: Option<&'a Unit>,
    pub all_files: &'a [AnalyzedFile],
    pub base_files: Option<&'a [AnalyzedFile]>,
    pub config: &'a MetricConfig,
    /// Shared by every metric of the run; what it holds is worked out from `all_files`.
    pub run_cache: &'a RunCache,
}

impl<'a> Ctx<'a> {
    /// A run over `all_files` with no file, unit or base, and the default configuration.
    pub fn of_run(all_files: &'a [AnalyzedFile], run_cache: &'a RunCache) -> Self {
        static DEFAULT: MetricConfig = MetricConfig {
            thresholds: None,
            assertion_macros: None,
        };
        Self {
            file: None,
            unit: None,
            all_files,
            base_files: None,
            config: &DEFAULT,
            run_cache,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MetricConfig {
    /// Value metrics only.
    pub thresholds: Option<Thresholds>,
    /// The names a project's own test framework asserts with, matched as prefixes of called names; `None` for a metric
    /// that reads no assertions.
    pub assertion_macros: Option<Vec<String>>,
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
