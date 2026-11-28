//! Runs the registered metrics over analyzed files and returns their findings in a stable order.

use crate::{
    AnalyzedFile, Ctx, Finding, Location, Metric, MetricConfig, RepoPath, Scope, Severity, Unit,
};
use rayon::prelude::*;
use tree_sitter::Node;

/// Reported once per file whose code the parser could not fully read; the units holding the errors are skipped.
pub const PARSE_ERROR: &str = "PZ-PARSE";
const PARSE_ERROR_VERSION: u32 = 1;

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
        self.entries.push(Entry { metric, config });
    }

    fn run<'a>(&'a self, scope: Scope, base: Ctx<'a>) -> impl Iterator<Item = Finding> + 'a {
        self.entries
            .iter()
            .filter(move |entry| entry.metric.scope() == scope)
            .flat_map(move |entry| {
                entry.metric.run(&Ctx {
                    config: &entry.config,
                    ..base
                })
            })
    }
}

/// Runs every metric of `registry` on `files` and returns the findings sorted by file, line, metric (then unit,
/// fingerprint and message), so the output is the same on every run whatever the thread scheduling.
///
/// Units that are not [measurable](AnalyzedFile::is_measurable) are skipped; a file with parse errors gets one
/// `PZ-PARSE` Info. `PerDiff` metrics don't run yet: there is no diff to give them.
pub fn run_metrics(registry: &Registry, files: &[AnalyzedFile]) -> Vec<Finding> {
    let mut findings: Vec<Finding> = files
        .par_iter()
        .flat_map_iter(|file| run_on_file(registry, file, files))
        .collect();
    findings.extend(registry.run(Scope::CrossFile, unconfigured(None, None, files)));
    findings.par_sort_unstable_by(|a, b| sort_key(a).cmp(&sort_key(b)));
    findings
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
    let measurable = file.units().iter().filter(|unit| file.is_measurable(unit));
    let mut findings: Vec<Finding> = measurable
        .flat_map(|unit| {
            registry.run(
                Scope::PerUnit,
                unconfigured(Some(file), Some(unit), all_files),
            )
        })
        .collect();
    if file
        .file_unit()
        .is_some_and(|unit| file.is_measurable(unit))
    {
        findings.extend(registry.run(Scope::PerFile, unconfigured(Some(file), None, all_files)));
    }
    findings.extend(parse_error_finding(file));
    findings
}

fn parse_error_finding(file: &AnalyzedFile) -> Option<Finding> {
    if !file.parsed().has_parse_errors() {
        return None;
    }
    let error = first_error(file.parsed().tree().root_node())?;
    let line = error.start_position().row + 1;
    let location = Location {
        line,
        ..file.location(file.file_unit()?)
    };
    Some(Finding::measured(
        PARSE_ERROR,
        PARSE_ERROR_VERSION,
        location,
        "",
        1.0,
        None,
        Severity::Info,
        format!(
            "code the parser cannot read (first at line {line}); units containing it were not measured"
        ),
    ))
}

/// The first `ERROR` or `MISSING` node in source order, descending only into subtrees that contain one.
fn first_error(root: Node) -> Option<Node> {
    let mut node = root;
    loop {
        if node.is_error() || node.is_missing() {
            return Some(node);
        }
        let mut cursor = node.walk();
        node = node.children(&mut cursor).find(|child| child.has_error())?;
    }
}
