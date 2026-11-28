use crate::analysis::analyze;
use crate::print;
use clap::ValueEnum;
use pierzu_core::{AnalyzedFile, Finding, Health};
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

/// Prints the report on stdout. Findings never fail the run yet: failing is the ratchet's job. The
/// configuration is the `pierzu.toml` at the project root (the repository root, or the analyzed folder outside
/// a repository).
pub fn run(args: &Args) -> Result<(), String> {
    let analyzed = analyze(&args.path)?;
    let files = &analyzed.loaded.files;
    let sizes = files
        .iter()
        .map(|file| (file.path().clone(), pierzu_lang::production_loc(file)));
    let health = Health::new(sizes, production_findings(&analyzed.findings, files));
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        findings: &analyzed.findings,
        skipped: &analyzed.loaded.errors,
        health: &health,
        suppressed: analyzed.suppressed,
    };
    let report = match args.format {
        Format::Text => text(&analysis),
        Format::Json => json(&analysis).map_err(|error| format!("cannot write JSON: {error}"))?,
    };
    print(&report)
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
