use crate::{Analysis, severity_name};
use pierzu_core::Finding;
use serde::Serialize;

/// The version of the JSON shape. Any change to the shape bumps it (the output is an API for agents and CI).
const JSON_VERSION: u32 = 1;

#[derive(Serialize)]
struct Output<'a> {
    version: u32,
    tool_version: &'a str,
    summary: Summary,
    findings: Vec<JsonFinding<'a>>,
    /// Files or folders that could not be analyzed, so a consumer knows the result is incomplete.
    skipped: &'a [String],
}

#[derive(Serialize)]
struct Summary {
    files: usize,
    findings: usize,
    errors: usize,
    warnings: usize,
    info: usize,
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
            severity: severity_name(finding.severity()),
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
            files: analysis.files,
            findings: analysis.findings.len(),
            errors: tally.errors,
            warnings: tally.warnings,
            info: tally.info,
        },
        findings: analysis.findings.iter().map(JsonFinding::from).collect(),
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
        insta::assert_snapshot!(json(&sample::analysis(&findings)).unwrap());
    }
}
