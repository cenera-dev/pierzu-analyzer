use crate::Analysis;
use pierzu_core::{BaselineEntry, Change, Comparison, FileHealth, Finding};
use serde::Serialize;

/// The version of the JSON shape. Any change to the shape bumps it (the output is an API for agents and CI).
const JSON_VERSION: u32 = 5;

#[derive(Serialize)]
struct Output<'a> {
    version: u32,
    tool_version: &'a str,
    summary: Summary,
    findings: Vec<JsonFinding<'a>>,
    files: Vec<JsonFile<'a>>,
    /// Files or folders that could not be analyzed, so a consumer knows the result is incomplete.
    skipped: &'a [String],
    ratchet: Option<JsonRatchet<'a>>,
}

#[derive(Serialize)]
struct JsonRatchet<'a> {
    passed: bool,
    new: Vec<JsonChange<'a>>,
    worse: Vec<JsonChange<'a>>,
    improved: Vec<JsonChange<'a>>,
    fixed: Vec<JsonFixed<'a>>,
    version_changes: Vec<JsonVersionChange<'a>>,
    unmeasured_in_baseline: &'a [String],
    baseline_edit: Option<JsonBaselineEdit>,
}

#[derive(Serialize)]
struct JsonBaselineEdit {
    added: usize,
    removed: usize,
    raised: usize,
}

#[derive(Serialize)]
struct JsonChange<'a> {
    fingerprint: &'a str,
    metric: &'a str,
    file: &'a str,
    line: usize,
    unit: &'a str,
    value: f64,
    baseline_value: Option<f64>,
    fails: bool,
}

#[derive(Serialize)]
struct JsonFixed<'a> {
    fingerprint: &'a str,
    metric: &'a str,
    file: &'a str,
    unit: &'a str,
    value: f64,
}

impl<'a> From<&'a BaselineEntry> for JsonFixed<'a> {
    fn from(entry: &'a BaselineEntry) -> Self {
        Self {
            fingerprint: &entry.fingerprint,
            metric: &entry.metric,
            file: &entry.file,
            unit: &entry.unit,
            value: entry.value,
        }
    }
}

#[derive(Serialize)]
struct JsonVersionChange<'a> {
    metric: &'a str,
    baseline_version: Option<u32>,
    version: u32,
}

impl<'a> From<&'a Comparison> for JsonRatchet<'a> {
    fn from(comparison: &'a Comparison) -> Self {
        let changes = |changes: &'a [Change]| {
            changes
                .iter()
                .map(|change| JsonChange {
                    fingerprint: &change.fingerprint,
                    metric: change.metric,
                    file: &change.file,
                    line: change.line,
                    unit: &change.unit,
                    value: change.value,
                    baseline_value: change.baseline_value,
                    fails: change.fails,
                })
                .collect()
        };
        Self {
            passed: comparison.passed(),
            new: changes(&comparison.new),
            worse: changes(&comparison.worse),
            improved: changes(&comparison.improved),
            fixed: comparison.fixed.iter().map(JsonFixed::from).collect(),
            version_changes: comparison
                .version_changes
                .iter()
                .map(|change| JsonVersionChange {
                    metric: &change.metric,
                    baseline_version: change.baseline_version,
                    version: change.version,
                })
                .collect(),
            unmeasured_in_baseline: &comparison.unmeasured_in_baseline,
            baseline_edit: comparison.baseline_edit.map(|edit| JsonBaselineEdit {
                added: edit.added,
                removed: edit.removed,
                raised: edit.raised,
            }),
        }
    }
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
        ratchet: analysis.ratchet.map(JsonRatchet::from),
    };
    let mut text = serde_json::to_string_pretty(&output)?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Analysis, sample};

    #[test]
    fn shape_is_stable() {
        let findings = sample::findings();
        let health = sample::health(&findings);
        insta::assert_snapshot!(json(&sample::analysis(&findings, &health)).unwrap());
    }

    #[test]
    fn ratchet_shape_is_stable() {
        let findings = sample::findings();
        let health = sample::health(&findings);
        let comparison = sample::comparison();
        let analysis = Analysis {
            ratchet: Some(&comparison),
            ..sample::analysis(&findings, &health)
        };
        insta::assert_snapshot!(json(&analysis).unwrap());
    }
}
