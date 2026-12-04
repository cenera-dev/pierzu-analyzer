use crate::analysis::{Analyzed, analyze, measured};
use crate::changed_since::compare_with;
use crate::{print, tell};
use clap::ValueEnum;
use pierzu_core::{AnalyzedFile, BEST_SCORE, Finding, Health};
use pierzu_lang::project_root;
use pierzu_report::{
    Analysis, Measured, SARIF_RESULT_LIMIT, comparison_json, comparison_sarif, comparison_text,
    json, sarif, text,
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
    /// Exit with code 1 when Pierzu measured less than this share of the code lines of the analyzed files (of the
    /// whole project with --changed-since), 1 to 100 percent.
    #[arg(long, value_name = "PERCENT", value_parser = clap::value_parser!(u32).range(1..=100))]
    min_coverage: Option<u32>,
    /// Report only what the working tree makes new or worse since the last commit in common with this branch, tag or
    /// full commit id: exit code 1 when there is something, 3 when a change needs a person (a new pierzu-ignore or
    /// switched-off lint, a skipped or removed test, a test with fewer assertions, an expected value of a test changed with
    /// the production code, a changed pierzu.toml, code that is no longer analyzed or became test code). Runs git: only
    /// for repositories you trust.
    #[arg(long, value_name = "REFERENCE")]
    changed_since: Option<String>,
    /// Colour in the text report. `auto` colours only a terminal, and follows the NO_COLOR and CLICOLOR_FORCE
    /// environment variables.
    #[arg(long, value_enum, value_name = "WHEN", default_value_t = clap::ColorChoice::Auto)]
    color: clap::ColorChoice,
}

impl Args {
    /// Only the text report has colour; the reports for tools are written as they are.
    fn colour(&self) -> Option<anstream::ColorChoice> {
        let Format::Text = self.format else {
            return None;
        };
        Some(match self.color {
            clap::ColorChoice::Auto => anstream::ColorChoice::Auto,
            clap::ColorChoice::Always => anstream::ColorChoice::Always,
            clap::ColorChoice::Never => anstream::ColorChoice::Never,
        })
    }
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
        let (report, result) = whole_report(args)?;
        print(&report, args.colour())?;
        return Ok(outcome(args, &result));
    };
    check_change(args, reference)
}

fn check_change(args: &Args, reference: &str) -> Result<Outcome, String> {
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
    let result = ProjectResult {
        health: match args.min_health.is_some() && comparison.has_files {
            true => Some(health(&analyze(&project_root(&args.path))?).score),
            false => None,
        },
        measured: comparison.has_files.then_some(comparison.measured),
    };
    print(&comparison.report, args.colour())?;
    let outcome = outcome(args, &result);
    if comparison.needs_human {
        return Ok(Outcome::NeedsHuman);
    }
    Ok(match outcome {
        Outcome::Passed if comparison.is_worse => Outcome::Failed,
        outcome => outcome,
    })
}

/// What the minimums judge. With `--changed-since` the health is that of a plain check of the project as it is, with its
/// own `pierzu.toml`, and the measured lines are those that the report shows, of the whole project as it is in the
/// working tree. They count the files that the comparison analyzes, and as not measured the files that cannot be read
/// or are over a limit now, also when they are over a limit in the base. They leave out other code, files in Git LFS,
/// and files that are within the limits now but over a limit in the base.
struct ProjectResult {
    health: Option<u32>,
    measured: Option<Measured>,
}

fn whole_report(args: &Args) -> Result<(String, ProjectResult), String> {
    let analyzed = analyze(&args.path)?;
    let health = health(&analyzed);
    let measured = measured(&analyzed.loaded);
    let skipped = analyzed.loaded.skipped();
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        findings: &analyzed.findings,
        skipped: &skipped,
        health: &health,
        suppressed: analyzed.suppressed,
        measured: &measured,
        configuration: &analyzed.configuration,
        export_macros: &analyzed.loaded.export_macros,
    };
    let report = match args.format {
        Format::Text => text(&analysis),
        Format::Json => json(&analysis).map_err(|error| format!("cannot write JSON: {error}"))?,
        Format::Sarif => {
            warn_above_sarif_limit(analysis.findings.len());
            sarif(&analysis).map_err(|error| format!("cannot write SARIF: {error}"))?
        }
    };
    let result = ProjectResult {
        health: Some(health.score),
        measured: Some(measured),
    };
    Ok((report, result))
}

fn warn_above_sarif_limit(results: usize) {
    if results > SARIF_RESULT_LIMIT {
        eprintln!(
            "pierzu: warning: {results} results; the SARIF report has the {SARIF_RESULT_LIMIT} most severe, the most that GitHub code scanning takes"
        );
    }
}

/// A minimum is checked only when its value is known. Both minimums are told.
fn outcome(args: &Args, result: &ProjectResult) -> Outcome {
    let low_health = result
        .health
        .zip(args.min_health)
        .filter(|(score, minimum)| score < minimum);
    if let Some((score, minimum)) = low_health {
        tell(&format!(
            "health {score}/{BEST_SCORE} is below the minimum {minimum}"
        ));
    }
    let low_coverage = result
        .measured
        .as_ref()
        .zip(args.min_coverage)
        .filter(|(measured, minimum)| measured.is_below(*minimum));
    if let Some((measured, minimum)) = low_coverage {
        tell(&format!(
            "measured {} of the code lines, below the minimum {minimum}",
            measured.share_text()
        ));
    }
    if low_health.is_some() || low_coverage.is_some() {
        Outcome::Failed
    } else {
        Outcome::Passed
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
