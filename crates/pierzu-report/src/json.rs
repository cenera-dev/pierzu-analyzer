use crate::Analysis;
use pierzu_core::{FileHealth, Finding};
use serde::Serialize;

/// The version of the JSON report. Any change to the shape or to the metric names bumps it (the output is an API for agents and CI).
const JSON_VERSION: u32 = 8;

#[derive(Serialize)]
struct Output<'a> {
    version: u32,
    tool_version: &'a str,
    summary: Summary,
    findings: Vec<JsonFinding<'a>>,
    files: Vec<JsonFile<'a>>,
    /// Files or folders that could not be analyzed, so a consumer knows the result is incomplete.
    skipped: &'a [String],
}

#[derive(Serialize)]
struct JsonFile<'a> {
    file: &'a str,
    lines_of_code: usize,
    score: u32,
}

impl<'a> From<&'a FileHealth> for JsonFile<'a> {
    fn from(health: &'a FileHealth) -> Self {
        Self {
            file: health.file.as_str(),
            lines_of_code: health.lines_of_code,
            score: health.score,
        }
    }
}

#[derive(Serialize)]
struct Summary {
    files: usize,
    findings: usize,
    errors: usize,
    warnings: usize,
    info: usize,
    suppressed: usize,
    /// The project's health, 1-100.
    score: u32,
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
        }
    }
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
        },
        findings: analysis.findings.iter().map(JsonFinding::from).collect(),
        files: analysis.health.files.iter().map(JsonFile::from).collect(),
        skipped: analysis.skipped,
    };
    let mut text = serde_json::to_string_pretty(&output)?;
    text.push('\n');
    Ok(text)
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
}
