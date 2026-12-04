use crate::{Analysis, ComparedReport, ConfigurationEffect, Measured, NeedsHuman};
use pierzu_core::{FileHealth, Finding, Regression, Status};
use serde::Serialize;

/// The version of the JSON report. Any change to the shape or to the metric names bumps it (the output is an API for agents and CI).
const JSON_VERSION: u32 = 14;

#[derive(Serialize)]
struct Output<'a> {
    version: u32,
    tool_version: &'a str,
    summary: Summary<'a>,
    findings: Vec<JsonFinding<'a>>,
    files: Vec<JsonFile<'a>>,
    /// Files or folders that could not be analyzed, so a consumer knows the result is incomplete.
    skipped: &'a [String],
}

#[derive(Serialize)]
struct JsonFile<'a> {
    file: &'a str,
    lines_of_code: usize,
    /// Test code included, unlike `lines_of_code`.
    code_lines: usize,
    measured_lines: usize,
    score: u32,
}

impl<'a> JsonFile<'a> {
    fn of(health: &'a FileHealth, measured: &Measured) -> Self {
        let file = measured
            .per_file
            .get(&health.file)
            .copied()
            .unwrap_or_default();
        Self {
            file: health.file.as_str(),
            lines_of_code: health.lines_of_code,
            code_lines: file.lines,
            measured_lines: file.measured_lines,
            score: health.score,
        }
    }
}

#[derive(Serialize)]
struct JsonMeasured {
    lines: usize,
    measured_lines: usize,
    /// Percent, rounded down to one decimal.
    share: f64,
}

impl From<&Measured> for JsonMeasured {
    fn from(measured: &Measured) -> Self {
        Self {
            lines: measured.lines,
            measured_lines: measured.measured_lines,
            share: measured.share(),
        }
    }
}

#[derive(Serialize)]
struct Summary<'a> {
    files: usize,
    findings: usize,
    errors: usize,
    warnings: usize,
    info: usize,
    suppressed: usize,
    /// The project's health, 1-100.
    score: u32,
    measured: JsonMeasured,
    configuration: &'a ConfigurationEffect,
    export_macros: &'a [String],
}

#[derive(Serialize)]
struct JsonFinding<'a> {
    metric: &'static str,
    metric_version: u32,
    file: &'a str,
    line: usize,
    unit: &'a str,
    value: f64,
    threshold: Option<f64>,
    severity: &'static str,
    message: &'a str,
    fingerprint: &'a str,
    hint: Option<&'static str>,
}

impl<'a> From<&'a Finding> for JsonFinding<'a> {
    fn from(finding: &'a Finding) -> Self {
        Self {
            metric: finding.metric(),
            metric_version: finding.metric_version(),
            file: finding.file().as_str(),
            line: finding.line(),
            unit: finding.unit(),
            value: finding.value(),
            threshold: finding.threshold(),
            severity: finding.severity().as_str(),
            message: finding.message(),
            fingerprint: finding.fingerprint(),
            hint: finding.hint(),
        }
    }
}

#[derive(Serialize)]
struct ComparedOutput<'a> {
    version: u32,
    tool_version: &'a str,
    comparison: Comparison<'a>,
    findings: Vec<ComparedFinding<'a>>,
    /// Changes that a person has to look at.
    needs_human: &'a [NeedsHuman],
    /// Files over a safety limit, left out of the comparison.
    skipped: &'a [String],
    measured: JsonMeasured,
    configuration: &'a ConfigurationEffect,
    export_macros: &'a [String],
}

#[derive(Serialize)]
struct Comparison<'a> {
    reference: &'a str,
    base: &'a str,
    new: usize,
    worse: usize,
    failing: usize,
    information: usize,
    files_in_git_lfs: usize,
}

#[derive(Serialize)]
struct ComparedFinding<'a> {
    #[serde(flatten)]
    finding: JsonFinding<'a>,
    status: &'static str,
    base_value: Option<f64>,
}

impl<'a> From<&Regression<'a>> for ComparedFinding<'a> {
    fn from(regression: &Regression<'a>) -> Self {
        Self {
            finding: JsonFinding::from(regression.finding()),
            status: status_name(regression.status()),
            base_value: regression.base_value(),
        }
    }
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::New => "new",
        Status::Worse => "worse",
    }
}

/// What a change makes new or worse: pretty-printed JSON ending in a newline, like [`json`].
pub fn comparison_json(report: &ComparedReport) -> serde_json::Result<String> {
    let regressions = report.regressions;
    let count = |status: Status| {
        regressions
            .iter()
            .filter(|one| one.status() == status)
            .count()
    };
    let failing = regressions.iter().filter(|one| one.fails()).count();
    let output = ComparedOutput {
        version: JSON_VERSION,
        tool_version: report.tool_version,
        comparison: Comparison {
            reference: report.reference,
            base: report.base,
            new: count(Status::New),
            worse: count(Status::Worse),
            failing,
            information: regressions.len() - failing,
            files_in_git_lfs: report.files_in_git_lfs,
        },
        findings: regressions.iter().map(ComparedFinding::from).collect(),
        needs_human: report.needs_human,
        skipped: report.not_compared,
        measured: JsonMeasured::from(report.measured),
        configuration: report.configuration,
        export_macros: report.export_macros,
    };
    crate::pretty_json(&output)
}

/// Pretty-printed JSON ending in a newline; no timestamps or machine paths, so the same code always gives the
/// same bytes.
pub fn json(analysis: &Analysis) -> serde_json::Result<String> {
    let tally = analysis.tally();
    let output = Output {
        version: JSON_VERSION,
        tool_version: analysis.tool_version,
        summary: Summary {
            files: analysis.health.files.len(),
            findings: analysis.findings.len(),
            errors: tally.errors,
            warnings: tally.warnings,
            info: tally.info,
            suppressed: analysis.suppressed,
            score: analysis.health.score,
            measured: JsonMeasured::from(analysis.measured),
            configuration: analysis.configuration,
            export_macros: analysis.export_macros,
        },
        findings: analysis.findings.iter().map(JsonFinding::from).collect(),
        files: analysis
            .health
            .files
            .iter()
            .map(|file| JsonFile::of(file, analysis.measured))
            .collect(),
        skipped: analysis.skipped,
    };
    crate::pretty_json(&output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn shape_is_stable() {
        let findings = sample::findings();
        let health = sample::health(&findings);
        insta::assert_snapshot!(json(&sample::analysis(&findings, &health)).unwrap());
    }

    #[test]
    fn a_comparison_has_the_status_and_the_value_in_the_base() {
        let report = sample::comparison(&[], 0);
        let expected = "{\n  \"version\": 14,\n  \"tool_version\": \"0.0.0-test\",\n  \"comparison\": {\n    \"reference\": \"main\",\n    \
                        \"base\": \"0123456789abcdef\",\n    \"new\": 0,\n    \"worse\": 0,\n    \"failing\": 0,\n    \"information\": 0,\n    \
                        \"files_in_git_lfs\": 0\n  },\n  \
                        \"findings\": [],\n  \"needs_human\": [],\n  \"skipped\": [],\n  \"measured\": {\n    \"lines\": 210,\n    \
                        \"measured_lines\": 210,\n    \"share\": 100.0\n  },\n  \"configuration\": {\n    \
                        \"switched_off\": [],\n    \"allowed_in_some_files\": [],\n    \"ignored\": 0\n  },\n  \"export_macros\": []\n}\n";
        assert_eq!(comparison_json(&report).unwrap(), expected);
    }
}
