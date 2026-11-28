//! Runs the registered metrics over analyzed files and returns their findings in a stable order.

use crate::{
    AnalyzedFile, Ctx, Diff, Finding, FindingBasics, Location, Metric, MetricConfig, RepoPath,
    Scope, Severity, TestCode, Unit,
};
use rayon::prelude::*;

/// Reported once per file whose code the parser could not fully read; the units holding the errors are skipped.
pub const PARSE_ERROR: &str = "PZ-PARSE";
pub(crate) const PARSE_ERROR_VERSION: u32 = 1;

#[derive(Default)]
pub struct Registry {
    entries: Vec<Entry>,
}

struct Entry {
    metric: Box<dyn Metric>,
    config: MetricConfig,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `metric` with its default configuration.
    pub fn register(&mut self, metric: Box<dyn Metric>) {
        let config = metric.default_config();
        self.register_with(metric, config);
    }

    /// Adds `metric` with `config` (a configuration file's overrides of its default).
    pub fn register_with(&mut self, metric: Box<dyn Metric>, config: MetricConfig) {
        self.entries.push(Entry { metric, config });
    }

    /// The configuration the metric with this ID runs with; `None` when it is not registered.
    pub fn config(&self, id: &str) -> Option<&MetricConfig> {
        self.entries
            .iter()
            .find(|entry| entry.metric.id() == id)
            .map(|entry| &entry.config)
    }

    pub fn ids(&self) -> impl Iterator<Item = &'static str> {
        self.entries.iter().map(|entry| entry.metric.id())
    }

    fn of_scope(&self, scope: Scope) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(move |entry| entry.metric.scope() == scope)
    }
}

impl Entry {
    fn run(&self, base: Ctx) -> Vec<Finding> {
        self.metric.run(&Ctx {
            config: &self.config,
            ..base
        })
    }
}

/// Runs every metric of `registry` on `files` and returns the findings sorted by file, line, metric (then unit,
/// fingerprint and message), so the output is the same on every run whatever the thread scheduling.
///
/// Each metric gets the units its [`TestCode`] accepts that hold no parse error; a file with parse errors gets one
/// `PZ-PARSE` Info. `PerDiff` metrics run apart, on a change: see [`run_diff_metrics`].
pub fn run_metrics(registry: &Registry, files: &[AnalyzedFile]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = files
        .par_iter()
        .flat_map_iter(|file| run_on_file(registry, file, files))
        .collect();
    for entry in registry.of_scope(Scope::CrossFile) {
        findings.extend(entry.run(unconfigured(None, None, files)));
    }
    sort_findings(&mut findings);
    findings
}

/// Runs the `PerDiff` metrics of `registry` on `diff`, in the engine's order.
pub fn run_diff_metrics(registry: &Registry, diff: &Diff) -> Vec<Finding> {
    let mut findings: Vec<Finding> = registry
        .of_scope(Scope::PerDiff)
        .flat_map(|entry| {
            entry.run(Ctx {
                diff: Some(diff),
                ..unconfigured(None, None, &[])
            })
        })
        .collect();
    sort_findings(&mut findings);
    findings
}

/// The engine's order: by file, line, metric, then unit, fingerprint and message.
pub fn sort_findings(findings: &mut [Finding]) {
    findings.par_sort_unstable_by(|a, b| sort_key(a).cmp(&sort_key(b)));
}

/// The registry fills in each metric's own config.
fn unconfigured<'a>(
    file: Option<&'a AnalyzedFile>,
    unit: Option<&'a Unit>,
    all_files: &'a [AnalyzedFile],
) -> Ctx<'a> {
    static NONE: MetricConfig = MetricConfig { thresholds: None };
    Ctx {
        file,
        unit,
        all_files,
        diff: None,
        config: &NONE,
    }
}

fn sort_key(finding: &Finding) -> (&RepoPath, usize, &str, &str, &str, &str) {
    (
        finding.file(),
        finding.line(),
        finding.metric(),
        finding.unit(),
        finding.fingerprint(),
        finding.message(),
    )
}

fn run_on_file(
    registry: &Registry,
    file: &AnalyzedFile,
    all_files: &[AnalyzedFile],
) -> Vec<Finding> {
    let per_unit: Vec<&Entry> = registry.of_scope(Scope::PerUnit).collect();
    let mut findings = Vec::new();
    for unit in file.units() {
        let accepts = |entry: &&&Entry| entry.metric.test_code().accepts(unit.is_test);
        if !per_unit.iter().any(|entry| accepts(&entry)) || !file.is_readable(unit) {
            continue;
        }
        for entry in per_unit.iter().filter(accepts) {
            findings.extend(entry.run(unconfigured(Some(file), Some(unit), all_files)));
        }
    }
    if let Some(file_unit) = file.file_unit().filter(|unit| file.is_readable(unit)) {
        for entry in registry.of_scope(Scope::PerFile) {
            findings.extend(run_per_file(entry, file, file_unit, all_files));
        }
    }
    findings.extend(parse_error_finding(file));
    findings
}

/// A file unit is test code only when the whole file is, so a metric reading test code only runs on every file
/// holding some and keeps the findings on its lines; one on a line of production code (a whole-file result on
/// line 1, say) is dropped.
fn run_per_file(
    entry: &Entry,
    file: &AnalyzedFile,
    file_unit: &Unit,
    all_files: &[AnalyzedFile],
) -> Vec<Finding> {
    let test_code = entry.metric.test_code();
    let runs = match test_code {
        TestCode::Exclude => !file_unit.is_test,
        TestCode::Include => true,
        TestCode::Only => file.has_test_code(),
    };
    if !runs {
        return Vec::new();
    }
    let mut findings = entry.run(unconfigured(Some(file), None, all_files));
    if let TestCode::Only = test_code {
        findings.retain(|finding| file.is_test_line(finding.line()));
    }
    findings
}

fn parse_error_finding(file: &AnalyzedFile) -> Option<Finding> {
    let parsed = file.parsed();
    let error = parsed.first_unaccepted_error(parsed.tree().root_node())?;
    let line = error.start_position().row + 1;
    let location = Location {
        line,
        ..file.location(file.file_unit()?)
    };
    Some(Finding::measured(
        FindingBasics {
            metric: PARSE_ERROR,
            metric_version: PARSE_ERROR_VERSION,
            location,
            severity: Severity::Info,
            message: format!(
                "code the parser cannot read (first at line {line}); units containing it were not measured"
            ),
        },
        "",
        1.0,
        None,
    ))
}
