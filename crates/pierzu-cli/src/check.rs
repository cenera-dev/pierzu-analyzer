use crate::analysis::{Analyzed, analyze};
use crate::{print, tell};
use clap::ValueEnum;
use pierzu_core::{AnalyzedFile, BEST_SCORE, Finding, Health};
use pierzu_report::{Analysis, json, text};
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// A folder or a single file.
    path: PathBuf,
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// Exit with code 1 when the health of the analyzed code is below this score, 1 to 100.
    #[arg(long, value_name = "SCORE", value_parser = clap::value_parser!(u32).range(1..=i64::from(BEST_SCORE)))]
    min_health: Option<u32>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

pub enum Outcome {
    Passed,
    HealthBelowMinimum,
}

/// Prints the report on stdout.
pub fn run(args: &Args) -> Result<Outcome, String> {
    let analyzed = analyze(&args.path)?;
    let health = health(&analyzed);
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
    print(&report)?;
    if let Some(minimum) = args.min_health
        && health.score < minimum
    {
        tell(&format!(
            "health {}/{BEST_SCORE} is below the minimum {minimum}",
            health.score
        ));
        return Ok(Outcome::HealthBelowMinimum);
    }
    Ok(Outcome::Passed)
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
