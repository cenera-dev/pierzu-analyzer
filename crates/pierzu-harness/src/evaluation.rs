//! `pierzu-harness evaluate <evaluation folder> <report.html> [project folder...]`: how many planted defects each check
//! catches, how often it reports look-alike code that is fine, and how many of its findings on real projects a person
//! labelled right.

mod cases;
mod real_findings;
mod report;
mod scores;

pub use cases::{CaseOutcome, Weight};
pub use real_findings::RealFinding;
pub use scores::CheckScore;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::BTreeSet;
use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The share of right findings of a metric, from a triage of real findings done by hand.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriageRow {
    pub metric: String,
    pub source: String,
    pub sampled: usize,
    pub right: usize,
    pub wrong: usize,
    pub doubtful: usize,
}

pub struct Evaluation {
    pub cases: Vec<CaseOutcome>,
    pub real_findings: Vec<RealFinding>,
    pub scores: Vec<CheckScore>,
    pub triage: Vec<TriageRow>,
    /// Cases, projects and labels that could not be evaluated.
    pub failures: Vec<String>,
}

impl Evaluation {
    pub fn html(&self) -> String {
        report::html(self)
    }

    /// One line per check, for the terminal.
    pub fn summary(&self) -> String {
        report::summary(&self.scores)
    }
}

/// Where `run` builds the repositories of the cases when the caller has no folder of its own.
pub fn default_work_folder() -> PathBuf {
    crate::pierzu_run::workspace_root().join("target/tmp/evaluation")
}

/// Evaluates the cases of `evaluation_folder/cases/` in repositories below `work`, and labels the findings of the same
/// checks on `projects` with `evaluation_folder/corpus-labels.json`.
pub fn run(
    pierzu: &Path,
    evaluation_folder: &Path,
    work: &Path,
    projects: &[PathBuf],
) -> Result<Evaluation, String> {
    let labels: Vec<real_findings::Labelled> =
        read_json(&evaluation_folder.join("corpus-labels.json"))?;
    let triage = read_json(&evaluation_folder.join("triage.json"))?;
    remove_folder(work)?;
    let mut cases = Vec::new();
    let mut failures = Vec::new();
    for case in cases::case_folders(&evaluation_folder.join("cases"))? {
        match cases::evaluate(pierzu, &case, work) {
            Ok(outcome) => cases.push(outcome),
            Err(error) => failures.push(error),
        }
    }
    let checks: BTreeSet<String> = cases.iter().map(|case| case.check.clone()).collect();
    let real = real_findings::collect(pierzu, projects, &checks, labels);
    failures.extend(real.failures);
    Ok(Evaluation {
        scores: scores::scores(&cases, &real.findings),
        cases,
        real_findings: real.findings,
        triage,
        failures,
    })
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|error| at(path, &error))?;
    serde_json::from_str(&text).map_err(|error| at(path, &error))
}

/// Removes `folder` and what it holds; a missing folder is no error.
fn remove_folder(folder: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(at(folder, &error)),
        _ => Ok(()),
    }
}

fn at(path: &Path, error: &dyn fmt::Display) -> String {
    format!("{}: {error}", path.display())
}
