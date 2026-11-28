use crate::config::Config;
use clap::ValueEnum;
use pierzu_core::{AnalyzedFile, Finding, Health, run_metrics};
use pierzu_report::{Analysis, json, text};
use std::io::{ErrorKind, Write};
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

/// Prints the report on stdout and unreadable files as warnings on stderr. Findings never fail the run yet:
/// failing is the ratchet's job. Finding no file to analyze is an error, so a wrong path can't pass a CI gate.
/// The configuration is the `pierzu.toml` at the project root (the repository root, or the analyzed folder
/// outside a repository).
pub fn run(args: &Args) -> Result<(), String> {
    let metrics = pierzu_metrics::all();
    let config = Config::load(&pierzu_lang::project_root(&args.path), &metrics)?;
    let loaded = pierzu_lang::load_ignoring(&args.path, &config.ignore)
        .map_err(|error| error.to_string())?;
    for error in &loaded.errors {
        eprintln!("pierzu: warning: {error}");
    }
    if loaded.files.is_empty() {
        return Err(format!(
            "{}: no Rust or C++ files to analyze",
            args.path.display()
        ));
    }
    let mut findings = run_metrics(&config.registry(metrics), &loaded.files);
    findings.retain(|finding| config.reports(finding));
    let sizes = loaded
        .files
        .iter()
        .map(|file| (file.path().clone(), pierzu_lang::production_loc(file)));
    let health = Health::new(sizes, production_findings(&findings, &loaded.files));
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        findings: &findings,
        skipped: &loaded.errors,
        health: &health,
    };
    let report = match args.format {
        Format::Text => text(&analysis),
        Format::Json => json(&analysis).map_err(|error| format!("cannot write JSON: {error}"))?,
    };
    match std::io::stdout().lock().write_all(report.as_bytes()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            Err(format!("cannot write the report: {error}"))
        }
        // A reader that stops early (`pierzu check . | head`) is not a failure.
        _ => Ok(()),
    }
}

/// Findings outside test code: a metric that reads test code must not lower the health of production code.
fn production_findings<'a>(
    findings: &'a [Finding],
    files: &'a [AnalyzedFile],
) -> impl Iterator<Item = &'a Finding> {
    findings.iter().filter(|finding| {
        files
            .binary_search_by(|file| file.path().cmp(finding.file()))
            .map_or(true, |index| !files[index].is_test_line(finding.line()))
    })
}
