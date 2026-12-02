use crate::analysis::{Analyzed, analyze};
use crate::changed_since::compare_with;
use crate::{print, tell};
use clap::ValueEnum;
use pierzu_core::{AnalyzedFile, BEST_SCORE, Finding, Health};
use pierzu_lang::project_root;
use pierzu_report::{
    Analysis, SARIF_RESULT_LIMIT, comparison_json, comparison_sarif, comparison_text, json, sarif,
    text,
};
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// A folder or a single file.
    path: PathBuf,
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
    /// Exit with code 1 when the health of the analyzed code (of the whole project with --changed-since) is below this
    /// score, 1 to 100.
    #[arg(long, value_name = "SCORE", value_parser = clap::value_parser!(u32).range(1..=i64::from(BEST_SCORE)))]
    min_health: Option<u32>,
    /// Report only what the working tree makes new or worse since the last commit in common with this branch, tag or
    /// full commit id: exit code 1 when there is something, 3 when a change needs a person (a new pierzu-ignore or
    /// switched-off lint, a skipped or removed test, a changed pierzu.toml, code that is no longer analyzed or became test
    /// code). Runs git: only for repositories you trust.
    #[arg(long, value_name = "REFERENCE")]
    changed_since: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
    Sarif,
}

pub enum Outcome {
    Passed,
    Failed,
    NeedsHuman,
}

/// Prints the report on stdout.
pub fn run(args: &Args) -> Result<Outcome, String> {
    let Some(reference) = &args.changed_since else {
        let (report, health) = whole_report(args)?;
        print(&report)?;
        return Ok(outcome(args, Some(health.score)));
    };
    let comparison = compare_with(&args.path, reference, |report| match args.format {
        Format::Text => Ok(comparison_text(report)),
        Format::Json => {
            comparison_json(report).map_err(|error| format!("cannot write JSON: {error}"))
        }
        Format::Sarif => {
            warn_above_sarif_limit(report.regressions.len() + report.needs_human.len());
            comparison_sarif(report).map_err(|error| format!("cannot write SARIF: {error}"))
        }
    })?;
    let score = match args.min_health {
        Some(_) if comparison.has_files => {
            let root = project_root(&args.path);
            Some(health(&analyze(&root)?).score)
        }
        _ => None,
    };
    print(&comparison.report)?;
    let outcome = outcome(args, score);
    if comparison.needs_human {
        return Ok(Outcome::NeedsHuman);
    }
    Ok(match outcome {
        Outcome::Passed if comparison.is_worse => Outcome::Failed,
        outcome => outcome,
    })
}

fn whole_report(args: &Args) -> Result<(String, Health), String> {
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
        Format::Sarif => {
            warn_above_sarif_limit(analysis.findings.len());
            sarif(&analysis).map_err(|error| format!("cannot write SARIF: {error}"))?
        }
    };
    Ok((report, health))
}

fn warn_above_sarif_limit(results: usize) {
    if results > SARIF_RESULT_LIMIT {
        eprintln!(
            "pierzu: warning: {results} results; the SARIF report has the {SARIF_RESULT_LIMIT} most severe, the most that GitHub code scanning takes"
        );
    }
}

/// `score` is the health of the analyzed code, when it is known.
fn outcome(args: &Args, score: Option<u32>) -> Outcome {
    match (args.min_health, score) {
        (Some(minimum), Some(score)) if score < minimum => {
            tell(&format!(
                "health {score}/{BEST_SCORE} is below the minimum {minimum}"
            ));
            Outcome::Failed
        }
        _ => Outcome::Passed,
    }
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
