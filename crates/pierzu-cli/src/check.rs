use crate::analysis::{Analyzed, analyze};
use crate::baseline;
use crate::print;
use clap::ValueEnum;
use pierzu_core::{
    AnalyzedFile, BASELINE_PATH, BaselineEntry, Comparison, Finding, Health, Ratchet,
};
use pierzu_report::{Analysis, json, text};
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// A folder or a single file.
    path: PathBuf,
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// Prints the report on stdout; returns whether the ratchet passed (true without a baseline).
pub fn run(args: &Args) -> Result<bool, String> {
    let analyzed = analyze(&args.path)?;
    let comparison = compare_with_baseline(&analyzed)?;
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        findings: &analyzed.findings,
        skipped: &analyzed.loaded.errors,
        health: &health(&analyzed),
        suppressed: analyzed.suppressed,
        ratchet: comparison.as_ref(),
    };
    let report = match args.format {
        Format::Text => text(&analysis),
        Format::Json => json(&analysis).map_err(|error| format!("cannot write JSON: {error}"))?,
    };
    print(&report)?;
    Ok(comparison.is_none_or(|comparison| comparison.passed()))
}

/// The findings compared with `.pierzu/baseline.json` at the project root; `None` without one.
fn compare_with_baseline(analyzed: &Analyzed) -> Result<Option<Comparison>, String> {
    let Some(baseline) = baseline::read(&analyzed.project_root.join(BASELINE_PATH))? else {
        return Ok(None);
    };
    let ratchet = Ratchet {
        baseline: &baseline,
        versions: &analyzed.metric_versions,
        observed: &|entry: &BaselineEntry| analyzed.observes(&entry.metric, &entry.file),
    };
    Ok(Some(ratchet.compare(&analyzed.findings)))
}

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
