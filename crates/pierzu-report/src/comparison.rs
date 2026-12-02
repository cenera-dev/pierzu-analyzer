use crate::coverage::write_coverage;
use crate::text::finding_line;
use crate::{ConfigurationEffect, Measured, counted};
use pierzu_core::{Regression, Status};
use std::fmt::Write;

const SHORT_ID: usize = 10;

/// What a change makes new or worse. `regressions` are in the engine's order.
#[derive(Debug, Clone, Copy)]
pub struct ComparedReport<'a> {
    pub tool_version: &'a str,
    /// What the user compares with, and the commit that it has in common with the change.
    pub reference: &'a str,
    pub base: &'a str,
    pub regressions: &'a [Regression<'a>],
    pub needs_human: &'a [NeedsHuman],
    /// Of the whole project after the change.
    pub measured: &'a Measured,
    pub configuration: &'a ConfigurationEffect,
}

/// A change that a person has to look at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NeedsHuman {
    /// `pierzu_ignore`, `configuration`, `removed_test`, `skipped_test`, `lint_suppression`, `no_longer_analyzed` or
    /// `became_test_code`.
    pub kind: &'static str,
    pub file: String,
    /// 1-based; 0 for the whole file.
    pub line: usize,
    pub message: String,
}

/// `new`, `was 12` or `more than before`.
pub(crate) fn what_changed(regression: &Regression) -> String {
    match (regression.status(), regression.base_value()) {
        (Status::New, _) => "new".to_owned(),
        (Status::Worse, Some(value)) => format!("was {value}"),
        (Status::Worse, None) => "more than before".to_owned(),
    }
}

/// One line per regression, as in the report of a whole project with what it was at the end, then the totals.
pub fn comparison_text(report: &ComparedReport) -> String {
    let mut out = String::new();
    for regression in report.regressions {
        let finding = regression.finding();
        let _ = writeln!(
            out,
            "{}, {}",
            finding_line(finding),
            what_changed(regression)
        );
        if let Some(hint) = finding.hint() {
            let _ = writeln!(out, "  hint: {hint}");
        }
    }
    for change in report.needs_human {
        let line = match change.line {
            0 => String::new(),
            line => format!(":{line}"),
        };
        let _ = writeln!(
            out,
            "{}{line}: needs a human: {}",
            change.file, change.message
        );
    }
    let failing = report.regressions.iter().filter(|one| one.fails()).count();
    let others = report.regressions.len() - failing;
    let base = report.base.get(..SHORT_ID).unwrap_or(report.base);
    let _ = writeln!(
        out,
        "{} new or worse than {} ({base})",
        counted(failing, "finding"),
        report.reference
    );
    if others > 0 {
        let _ = writeln!(out, "{others} more only for information");
    }
    if !report.needs_human.is_empty() {
        let count = counted(report.needs_human.len(), "change");
        let _ = writeln!(out, "{count} that a person has to look at");
    }
    write_coverage(&mut out, report.measured, report.configuration);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_regression_is_only_the_total() {
        let report = ComparedReport {
            tool_version: "0.0.0-test",
            reference: "main",
            base: "0123456789abcdef",
            regressions: &[],
            needs_human: &[],
            measured: &crate::sample::ALL_MEASURED,
            configuration: &crate::sample::NO_CONFIGURATION,
        };
        let expected =
            "0 findings new or worse than main (0123456789)\nmeasured 100% of the code lines\n";
        assert_eq!(comparison_text(&report), expected);
    }
}
