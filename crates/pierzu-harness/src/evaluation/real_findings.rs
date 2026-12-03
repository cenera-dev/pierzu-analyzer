//! Findings of the evaluated checks on real projects, with the labels a person gave them after reading the code.

use crate::corpus::{folder_name, require_project_root};
use crate::pierzu_run::{CheckReport, ReportedFinding, TIME_LIMIT, check_json};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Label {
    Right,
    Wrong,
    /// The rule matches, but a person would not call it a problem. Counts as wrong.
    Doubtful,
}

impl Label {
    pub fn as_str(self) -> &'static str {
        match self {
            Label::Right => "right",
            Label::Wrong => "wrong",
            Label::Doubtful => "doubtful",
        }
    }
}

/// One entry of `corpus-labels.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Labelled {
    pub project: String,
    pub metric: String,
    pub file: String,
    pub line: usize,
    pub label: Label,
    pub why: String,
}

#[derive(Debug, Clone)]
pub struct RealFinding {
    pub project: String,
    pub metric: String,
    pub file: String,
    pub line: usize,
    pub unit: String,
    pub severity: String,
    pub message: String,
    pub label: Option<Labelled>,
}

pub struct RealFindings {
    pub findings: Vec<RealFinding>,
    pub failures: Vec<String>,
}

/// The findings of `checks` that a plain `pierzu check` gives on each of `projects`. Each label labels one finding; a
/// label of a measured project that labels none is listed as a failure, because its code moved or the finding is gone.
pub fn collect(
    pierzu: &Path,
    projects: &[PathBuf],
    checks: &BTreeSet<String>,
    labels: Vec<Labelled>,
) -> RealFindings {
    let mut unused = labels;
    let mut findings = Vec::new();
    let mut failures = Vec::new();
    let mut measured = BTreeSet::new();
    for folder in projects {
        let project = folder_name(folder);
        match project_report(pierzu, folder) {
            Ok(report) => {
                let reported = report.findings.into_iter();
                let wanted = reported.filter(|finding| checks.contains(&finding.metric));
                findings.extend(wanted.map(|finding| labelled(&project, finding, &mut unused)));
                measured.insert(project);
            }
            Err(error) => failures.push(format!("{}: {error}", folder.display())),
        }
    }
    let stale = unused
        .iter()
        .filter(|label| measured.contains(&label.project));
    failures.extend(stale.map(|label| {
        format!(
            "label of {} {}:{} ({}) matches no finding",
            label.project, label.file, label.line, label.metric
        )
    }));
    RealFindings { findings, failures }
}

/// A folder below the root of a project would be checked with the configuration of that project.
fn project_report(pierzu: &Path, folder: &Path) -> Result<CheckReport, String> {
    require_project_root(folder)?;
    let json = check_json(pierzu, folder, Stdio::null(), Instant::now() + TIME_LIMIT)?;
    serde_json::from_str(&json).map_err(|error| error.to_string())
}

fn labelled(project: &str, finding: ReportedFinding, unused: &mut Vec<Labelled>) -> RealFinding {
    let index = unused.iter().position(|label| {
        label.project == project
            && label.metric == finding.metric
            && label.file == finding.file
            && label.line == finding.line
    });
    RealFinding {
        project: project.to_owned(),
        metric: finding.metric,
        file: finding.file,
        line: finding.line,
        unit: finding.unit,
        severity: finding.severity,
        message: finding.message,
        label: index.map(|index| unused.remove(index)),
    }
}
