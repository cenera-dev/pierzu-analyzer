//! Reporters: turn an analysis result into text for people or JSON for tools.

mod json;
mod text;

pub use json::json;
pub use text::text;

use pierzu_core::{Comparison, Finding, Health, Severity};

/// What one analysis found. `findings` must be in the engine's order (sorted by file, line, metric), so every
/// report of the same code is byte-identical.
#[derive(Debug, Clone, Copy)]
pub struct Analysis<'a> {
    pub tool_version: &'a str,
    pub findings: &'a [Finding],
    /// Files or folders that could not be analyzed, one message each.
    pub skipped: &'a [String],
    pub health: &'a Health,
    /// How many findings inline suppressions removed.
    pub suppressed: usize,
    /// The comparison with the baseline; `None` when there is no baseline to compare with.
    pub ratchet: Option<&'a Comparison>,
    /// The findings and files cover part of the project (a change); the score still covers all of it.
    pub scoped: bool,
}

#[derive(Default)]
struct Tally {
    errors: usize,
    warnings: usize,
    info: usize,
}

impl Analysis<'_> {
    fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        for finding in self.findings {
            match finding.severity() {
                Severity::Error => tally.errors += 1,
                Severity::Warning => tally.warnings += 1,
                Severity::Info => tally.info += 1,
            }
        }
        tally
    }
}

#[cfg(test)]
pub(crate) mod sample {
    use super::*;
    use pierzu_core::{
        BaselineEdit, BaselineEntry, Change, FindingBasics, Location, MetricVersionChange, RepoPath,
    };

    pub fn finding(file: &str, line: usize, value: f64, severity: Severity) -> Finding {
        Finding::measured(
            FindingBasics {
                metric: "CX-01",
                metric_version: 1,
                location: Location {
                    unit: "crate::run".to_owned(),
                    file: RepoPath::new(file).unwrap(),
                    line,
                },
                severity,
                message: format!("cyclomatic complexity {value} (threshold 10)"),
            },
            "",
            value,
            Some(10.0),
        )
    }

    pub fn analysis<'a>(findings: &'a [Finding], health: &'a Health) -> Analysis<'a> {
        Analysis {
            tool_version: "0.0.0-test",
            findings,
            skipped: &[],
            health,
            suppressed: 1,
            ratchet: None,
            scoped: false,
        }
    }

    /// Four files; the test file has no production lines.
    pub fn health(findings: &[Finding]) -> Health {
        let sizes = [
            ("src/a.rs", 120),
            ("src/b.rs", 40),
            ("src/c.rs", 30),
            ("tests/t.rs", 0),
        ];
        let files =
            sizes.map(|(file, lines_of_code)| (RepoPath::new(file).unwrap(), lines_of_code));
        Health::new(files, findings)
    }

    /// One of each kind of change, a new finding whose metric changed version, and that version change.
    pub fn comparison() -> Comparison {
        let change = |unit: &str, baseline_value, value, fails| Change {
            fingerprint: format!("{unit}-fingerprint"),
            metric: "CX-01",
            file: "src/a.rs".to_owned(),
            line: 3,
            unit: unit.to_owned(),
            value,
            baseline_value,
            fails,
        };
        Comparison {
            new: vec![
                change("crate::added", None, 12.0, true),
                change("crate::recounted", None, 11.0, false),
            ],
            worse: vec![change("crate::grown", Some(12.0), 15.0, true)],
            improved: vec![change("crate::shrunk", Some(15.0), 12.5, false)],
            fixed: vec![BaselineEntry {
                fingerprint: "gone-fingerprint".to_owned(),
                metric: "ER-02".to_owned(),
                file: "src/b.rs".to_owned(),
                unit: "crate::gone".to_owned(),
                value: 1.0,
            }],
            version_changes: vec![MetricVersionChange {
                metric: "CX-01".to_owned(),
                baseline_version: Some(1),
                version: 2,
            }],
            unmeasured_in_baseline: vec!["src/c.rs".to_owned()],
            baseline_edit: Some(BaselineEdit {
                added: 2,
                removed: 1,
                raised: 1,
            }),
        }
    }

    pub fn findings() -> Vec<Finding> {
        vec![
            finding("src/a.rs", 3, 12.0, Severity::Warning),
            finding("src/b.rs", 7, 25.0, Severity::Error),
        ]
    }
}
