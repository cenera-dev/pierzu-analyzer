use crate::analysis::{Analyzed, analyze};
use crate::baseline;
use crate::print;
use crate::pull_request::PullRequest;
use clap::ValueEnum;
use pierzu_core::{
    AnalyzedFile, BASELINE_PATH, BaselineEdit, BaselineEntry, Comparison, Finding, Health, Ratchet,
    sort_findings,
};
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
    let scope = ReportScope(pull_request.as_ref());
    let mut findings = scope.findings(&analyzed.findings);
    let comparison = compare_with_baseline(&analyzed, scope, &findings)?;
    if let Some(pull_request) = &pull_request {
        let size = pull_request.size(&analyzed)?;
        findings.extend(analyzed.diff_findings(&size));
        sort_findings(&mut findings);
    }
    let mut health = health(&analyzed);
    health
        .files
        .retain(|file| scope.contains(file.file.as_str()));
    let analysis = Analysis {
        tool_version: env!("CARGO_PKG_VERSION"),
        findings: &findings,
        skipped: &analyzed.loaded.errors,
        health: &health,
        suppressed: scope.findings(&analyzed.suppressed).len(),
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

/// What the report covers: the files a pull request changes, or everything.
#[derive(Clone, Copy)]
struct ReportScope<'a>(Option<&'a PullRequest>);

impl ReportScope<'_> {
    fn contains(self, file: &str) -> bool {
        self.0.is_none_or(|pull_request| pull_request.changes(file))
    }

    fn findings(self, findings: &[Finding]) -> Vec<Finding> {
        findings
            .iter()
            .filter(|finding| self.contains(finding.file().as_str()))
            .cloned()
            .collect()
    }
}

/// `findings` (in scope) compared with the committed baseline, else with the pull request's merge-base; `None`
/// without either.
fn compare_with_baseline(
    analyzed: &Analyzed,
    scope: ReportScope,
    findings: &[Finding],
) -> Result<Option<Comparison>, String> {
    let committed = baseline::read(&analyzed.project_root.join(BASELINE_PATH))?;
    let (baseline, unmeasured_in_baseline, baseline_edit) = match (committed, scope.0) {
        (Some(committed), pull_request) => {
            let edit = pull_request.map(baseline_edit).transpose()?.flatten();
            (committed, BTreeSet::new(), edit)
        }
        (None, Some(pull_request)) => {
            let (baseline, unmeasured) = pull_request.base_baseline(analyzed)?;
            (baseline, unmeasured, None)
        }
        (None, None) => return Ok(None),
    };
    let observed = |entry: &BaselineEntry| {
        scope.contains(&entry.file) && analyzed.observes(&entry.metric, &entry.file)
    };
    let ratchet = Ratchet {
        baseline: &baseline,
        versions: &analyzed.metric_versions,
        observed: &observed,
        unmeasured_in_baseline: &unmeasured_in_baseline,
    };
    let mut comparison = ratchet.compare(findings);
    comparison.baseline_edit = baseline_edit;
    Ok(Some(comparison))
}

/// How the pull request edits the committed baseline, with a warning when it does (reviewers should see a change
/// accepting its own findings) or when that can't be told.
fn baseline_edit(pull_request: &PullRequest) -> Result<Option<BaselineEdit>, String> {
    match pull_request.baseline_edit()? {
        Ok(Some(edit)) => {
            eprintln!("pierzu: warning: the baseline changes in this pull request: {edit}");
            Ok(Some(edit))
        }
        Ok(None) => Ok(None),
        Err(error) => {
            eprintln!("pierzu: warning: {error}; the baseline's changes are not shown");
            Ok(None)
        }
    }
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
