//! Runs the registered metrics over analyzed files and returns their findings in a stable order.

use crate::{
    AnalyzedFile, Ctx, Finding, FindingBasics, Location, Metric, MetricConfig, Occurrence,
    RepoPath, RunCache, Scope, Severity, TestCode, Unit,
};
use rayon::prelude::*;

/// Reported for code the parser could not read as it is written.
pub const PARSE_ERROR: &str = "unreadable_code";
const PARSE_ERROR_VERSION: u32 = 1;
const PARSE_ERROR_HINT: &str = "Fix the code if it does not compile. For a C++ export macro, list it in `ignored_macros` in \
                                pierzu.toml. Do not change correct code only for the parser.";
const SWALLOWED_LINE_HINT: &str =
    "Delete the space or the backslash at the end of the preprocessor line.";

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

    /// The metrics whose suppressions are unused when they cover no finding: not those that report only what a change
    /// adds, which find nothing in the code as it is.
    pub fn ids_checked_for_unused_suppressions(&self) -> impl Iterator<Item = &'static str> {
        let entries = self.entries.iter();
        let checked = entries.filter(|entry| !entry.metric.reads_the_base());
        checked.map(|entry| entry.metric.id())
    }

    fn of_scope(&self, scope: Scope) -> impl Iterator<Item = &Entry> {
        self.entries
            .iter()
            .filter(move |entry| entry.metric.scope() == scope)
    }
}

impl Entry {
    fn measures(&self, readable: bool) -> bool {
        readable || self.metric.measures_around_errors()
    }

    fn run(&self, base: Ctx) -> Vec<Finding> {
        let findings = self.metric.run(&Ctx {
            config: &self.config,
            ..base
        });
        let hint = self.metric.hint();
        findings
            .into_iter()
            .map(|finding| finding.with_hint(hint))
            .collect()
    }
}

/// Runs every metric of `registry` on `files` and returns the findings sorted by file, line, metric (then unit,
/// fingerprint and message), so the output is the same on every run whatever the thread scheduling.
///
/// Each metric gets the units its [`TestCode`] accepts; those with a parse error only when it
/// [measures around errors](Metric::measures_around_errors). A file with parse errors gets one `unreadable_code` Info,
/// and one more for each preprocessor line that swallows the code below it.
pub fn run_metrics(registry: &Registry, files: &[AnalyzedFile]) -> Vec<Finding> {
    run_metrics_with_base(registry, files, None)
}

/// Like [`run_metrics`]; with the files of a `base`, `files` are a change to it, and the cross-file metrics get both.
pub fn run_metrics_with_base(
    registry: &Registry,
    files: &[AnalyzedFile],
    base_files: Option<&[AnalyzedFile]>,
) -> Vec<Finding> {
    let run_cache = RunCache::default();
    let mut findings: Vec<Finding> = files
        .par_iter()
        .flat_map_iter(|file| run_on_file(registry, file, files, &run_cache))
        .collect();
    for entry in registry.of_scope(Scope::CrossFile) {
        let ctx = Ctx {
            base_files,
            ..unconfigured(None, None, files, &run_cache)
        };
        findings.extend(entry.run(ctx));
    }
    sort_findings(&mut findings);
    findings
}

/// The engine's order: by file, line, metric, then unit, fingerprint and message.
pub(crate) fn sort_findings(findings: &mut [Finding]) {
    findings.par_sort_unstable_by(|a, b| sort_key(a).cmp(&sort_key(b)));
}

/// The registry fills in each metric's own config.
fn unconfigured<'a>(
    file: Option<&'a AnalyzedFile>,
    unit: Option<&'a Unit>,
    all_files: &'a [AnalyzedFile],
    run_cache: &'a RunCache,
) -> Ctx<'a> {
    Ctx {
        file,
        unit,
        ..Ctx::of_run(all_files, run_cache)
    }
}

pub(crate) fn sort_key(finding: &Finding) -> (&RepoPath, usize, &str, &str, &str, &str) {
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
    run_cache: &RunCache,
) -> Vec<Finding> {
    let per_unit: Vec<&Entry> = registry.of_scope(Scope::PerUnit).collect();
    let mut findings = Vec::new();
    for unit in file.units() {
        let accepts = |entry: &&&Entry| entry.metric.test_code().accepts(unit.is_test);
        if !per_unit.iter().any(|entry| accepts(&entry)) {
            continue;
        }
        let readable = file.is_readable(unit);
        let measured = per_unit
            .iter()
            .filter(accepts)
            .filter(|entry| entry.measures(readable));
        for entry in measured {
            findings.extend(entry.run(unconfigured(Some(file), Some(unit), all_files, run_cache)));
        }
    }
    if let Some(file_unit) = file.file_unit() {
        let readable = file.is_readable(file_unit);
        let per_file = registry.of_scope(Scope::PerFile);
        for entry in per_file.filter(|entry| entry.measures(readable)) {
            let ctx = unconfigured(Some(file), None, all_files, run_cache);
            findings.extend(run_per_file(entry, file, file_unit, ctx));
        }
    }
    findings.extend(parse_error_finding(file));
    findings.extend(swallowed_lines_findings(file));
    findings
}

/// A file unit is test code only when the whole file is, so a metric reading test code only runs on every file
/// holding some and keeps the findings on its lines; one on a line of production code (a whole-file result on
/// line 1, say) is dropped.
fn run_per_file(entry: &Entry, file: &AnalyzedFile, file_unit: &Unit, ctx: Ctx) -> Vec<Finding> {
    let test_code = entry.metric.test_code();
    let runs = match test_code {
        TestCode::Exclude => !file_unit.is_test,
        TestCode::Include => true,
        TestCode::Only => file.has_test_code(),
    };
    if !runs {
        return Vec::new();
    }
    let mut findings = entry.run(ctx);
    if let TestCode::Only = test_code {
        findings.retain(|finding| file.is_test_line(finding.line()));
    }
    findings
}

fn parse_error_finding(file: &AnalyzedFile) -> Option<Finding> {
    let parsed = file.parsed();
    let error = parsed.first_unaccepted_error(parsed.tree().root_node())?;
    let line = error.start_position().row + 1;
    let message = format!(
        "code the parser cannot read (first at line {line}); Pierzu did not measure all the code around it"
    );
    let basics = unreadable_code(file, file.file_unit()?, line, message);
    Some(Finding::measured(basics, "", 1.0, None).with_hint(PARSE_ERROR_HINT))
}

fn swallowed_lines_findings(file: &AnalyzedFile) -> Vec<Finding> {
    let swallowed = file.parsed().swallowed_lines();
    if swallowed.is_empty() {
        return Vec::new();
    }
    let Some(file_unit) = file.file_unit() else {
        return Vec::new();
    };
    let source: Vec<&str> = file.parsed().source().split('\n').collect();
    let directives = swallowed
        .iter()
        .map(|lines| source.get(*lines.start() - 1).copied().unwrap_or_default());
    let occurrences = Occurrence::number(directives);
    let message = "the parser joins this preprocessor line with the code below it; Pierzu did not measure all of \
                   that code";
    swallowed
        .iter()
        .zip(&occurrences)
        .map(|(lines, occurrence)| {
            let basics = unreadable_code(file, file_unit, *lines.start(), message.to_owned());
            Finding::presence(basics, occurrence).with_hint(SWALLOWED_LINE_HINT)
        })
        .collect()
}

fn unreadable_code(
    file: &AnalyzedFile,
    file_unit: &Unit,
    line: usize,
    message: String,
) -> FindingBasics {
    FindingBasics {
        metric: PARSE_ERROR,
        metric_version: PARSE_ERROR_VERSION,
        location: Location {
            line,
            ..file.location(file_unit)
        },
        severity: Severity::Info,
        message,
    }
}
