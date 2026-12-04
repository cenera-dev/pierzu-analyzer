//! Reporters: turn an analysis result into text for people, or JSON or SARIF for tools.

mod comparison;
mod coverage;
mod json;
mod percent;
mod sarif;
mod terminal;
mod text;

pub use comparison::{ComparedReport, NeedsHuman, comparison_text};
pub use coverage::{ConfigurationEffect, FileMeasured, Measured};
pub use json::{comparison_json, json};
pub use percent::RoundedDownPercent;
pub use sarif::{SARIF_RESULT_LIMIT, comparison_sarif, sarif};
pub use text::text;

use pierzu_core::{Finding, Health, Severity};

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
    pub measured: &'a Measured,
    pub configuration: &'a ConfigurationEffect,
    /// C++ export macros that Pierzu found by itself, in name order.
    pub export_macros: &'a [String],
}

/// Every report for tools is pretty-printed JSON that ends with a line end.
fn pretty_json(value: &impl serde::Serialize) -> serde_json::Result<String> {
    let mut text = serde_json::to_string_pretty(value)?;
    text.push('\n');
    Ok(text)
}

fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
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
    use pierzu_core::{FindingBasics, Location, RepoPath};

    pub fn finding(file: &str, line: usize, value: f64, severity: Severity) -> Finding {
        Finding::measured(
            FindingBasics {
                metric: "cyclomatic_complexity",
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

    pub fn comparison(needs_human: &[NeedsHuman], files_in_git_lfs: usize) -> ComparedReport<'_> {
        ComparedReport {
            tool_version: "0.0.0-test",
            reference: "main",
            base: "0123456789abcdef",
            regressions: &[],
            needs_human,
            files_in_git_lfs,
            not_compared: &[],
            measured: &ALL_MEASURED,
            configuration: &NO_CONFIGURATION,
            export_macros: &[],
        }
    }

    pub fn analysis<'a>(findings: &'a [Finding], health: &'a Health) -> Analysis<'a> {
        Analysis {
            tool_version: "0.0.0-test",
            findings,
            skipped: &[],
            health,
            suppressed: 1,
            measured: &ALL_MEASURED,
            configuration: &NO_CONFIGURATION,
            export_macros: &[],
        }
    }

    /// The four files of [`health`], every line measured; the test file has 20 lines of test code.
    pub static ALL_MEASURED: std::sync::LazyLock<Measured> = std::sync::LazyLock::new(|| {
        let lines = [
            ("src/a.rs", 120),
            ("src/b.rs", 40),
            ("src/c.rs", 30),
            ("tests/t.rs", 20),
        ];
        let per_file = lines.map(|(file, lines)| {
            let measured = crate::FileMeasured {
                lines,
                measured_lines: lines,
            };
            (RepoPath::new(file).unwrap(), measured)
        });
        let lines = lines.iter().map(|(_, lines)| lines).sum();
        Measured {
            lines,
            measured_lines: lines,
            per_file: per_file.into(),
        }
    });

    pub static NO_CONFIGURATION: ConfigurationEffect = ConfigurationEffect {
        switched_off: Vec::new(),
        allowed_in_some_files: Vec::new(),
        ignored: 0,
    };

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

    pub fn findings() -> Vec<Finding> {
        vec![
            finding("src/a.rs", 3, 12.0, Severity::Warning),
            finding("src/b.rs", 7, 25.0, Severity::Error),
        ]
    }
}
