use crate::config::Config;
use clap::ValueEnum;
use pierzu_core::run_metrics;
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
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        files: loaded.files.len(),
        findings: &findings,
        skipped: &loaded.errors,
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
