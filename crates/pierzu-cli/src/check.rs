use crate::analysis::{Analyzed, analyze};
use crate::baseline;
use crate::print;
use crate::pull_request::PullRequest;
use clap::ValueEnum;
use pierzu_core::{AnalyzedFile, BASELINE_PATH, BaselineEntry, Finding, Health, compare};
use pierzu_report::{Analysis, json, text};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// A folder or a single file.
    path: PathBuf,
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// The branch, tag or commit the change is for (e.g. `origin/main`): only the files changed since its
    /// merge-base with HEAD are reported, and without a committed baseline the findings are compared with that
    /// merge-base's.
    #[arg(long)]
    base: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// Prints the report on stdout; returns whether the ratchet passed (true without a baseline). The baseline is
/// `.pierzu/baseline.json` at the project root when it exists, else the merge-base with `--base`.
pub fn run(args: &Args) -> Result<bool, String> {
    let analyzed = analyze(&args.path)?;
    let pull_request = args
        .base
        .as_deref()
        .map(|base| PullRequest::open(&analyzed.project_root, base))
        .transpose()?;
    let in_scope = |file: &str| pull_request.as_ref().is_none_or(|pr| pr.changes(file));
    let committed = baseline::read(&analyzed.project_root.join(BASELINE_PATH))?;
    let (baseline, unmeasured_in_baseline) = match (committed, &pull_request) {
        (Some(committed), _) => (Some(committed), BTreeSet::new()),
        (None, Some(pull_request)) => {
            let (baseline, unmeasured) = pull_request.base_baseline(&analyzed)?;
            (Some(baseline), unmeasured)
        }
        (None, None) => (None, BTreeSet::new()),
    };
    let findings: Vec<Finding> = analyzed
        .findings
        .iter()
        .filter(|finding| in_scope(finding.file().as_str()))
        .cloned()
        .collect();
    let comparison = baseline.map(|baseline| {
        let observed = |entry: &BaselineEntry| {
            in_scope(&entry.file) && analyzed.observes(&entry.metric, &entry.file)
        };
        compare(
            &baseline,
            &findings,
            &analyzed.metric_versions,
            observed,
            &unmeasured_in_baseline,
        )
    });
    let mut health = health(&analyzed);
    health.files.retain(|file| in_scope(file.file.as_str()));
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        findings: &findings,
        skipped: &analyzed.loaded.errors,
        health: &health,
        suppressed: analyzed
            .suppressed
            .iter()
            .filter(|finding| in_scope(finding.file().as_str()))
            .count(),
        ratchet: comparison.as_ref(),
        scoped: pull_request.is_some(),
    };
    let report = match args.format {
        Format::Text => text(&analysis),
        Format::Json => json(&analysis).map_err(|error| format!("cannot write JSON: {error}"))?,
    };
    print(&report)?;
    Ok(comparison.is_none_or(|comparison| comparison.passed()))
}

/// The health of every analyzed file and of the project, whatever the report shows.
fn health(analyzed: &Analyzed) -> Health {
    let files = &analyzed.loaded.files;
    let sizes = files.iter().map(|file| {
        (
            file.path().clone(),
            pierzu_lang::production_lines_of_code(file),
        )
    });
    Health::new(sizes, production_findings(&analyzed.findings, files))
}

/// Findings outside test code: a metric that reads test code must not lower the health of production code.
fn production_findings<'a>(
    findings: &'a [Finding],
    files: &'a [AnalyzedFile],
) -> impl Iterator<Item = &'a Finding> {
    findings.iter().filter(|finding| {
        AnalyzedFile::position(files, finding.file())
            .is_none_or(|index| !files[index].is_test_line(finding.line()))
    })
}
