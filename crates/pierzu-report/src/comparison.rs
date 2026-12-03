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
    /// Left out of both sides: their code is not in Git.
    pub files_in_git_lfs: usize,
    /// Files over a safety limit, one message each (`src/big.cpp: larger than 10 MB, not compared`).
    pub not_compared: &'a [String],
    /// Of the whole project after the change.
    pub measured: &'a Measured,
    pub configuration: &'a ConfigurationEffect,
    /// Found in the base, and read so on both sides.
    pub export_macros: &'a [String],
}

/// A change that a person has to look at.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct NeedsHuman {
    /// `pierzu_ignore`, `configuration`, `removed_test`, `skipped_test`, `fewer_assertions`, `expected_value_changed`,
    /// `lint_suppression`, `no_longer_analyzed` or `became_test_code`.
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
        let _ = writeln!(out, "{}", needs_human_line(change));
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
    write_not_compared(&mut out, report);
    write_coverage(
        &mut out,
        report.measured,
        report.export_macros,
        report.configuration,
    );
    out
}

fn write_not_compared(out: &mut String, report: &ComparedReport) {
    if report.files_in_git_lfs > 0 {
        let count = counted(report.files_in_git_lfs, "file");
        let _ = writeln!(out, "{count} in Git LFS not compared");
    }
    for file in report.not_compared {
        let _ = writeln!(out, "{file}");
    }
}

/// `file:line: needs a human: message`, without the line for the whole file.
fn needs_human_line(change: &NeedsHuman) -> String {
    let line = match change.line {
        0 => String::new(),
        line => format!(":{line}"),
    };
    format!("{}{line}: needs a human: {}", change.file, change.message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::comparison;

    #[test]
    fn no_regression_is_only_the_total() {
        let expected =
            "0 findings new or worse than main (0123456789)\nmeasured 100% of the code lines\n";
        assert_eq!(comparison_text(&comparison(&[], 0)), expected);
    }

    #[test]
    fn files_over_a_limit_are_named_after_those_in_git_lfs() {
        let not_compared = ["src/big.cpp: larger than 10 MB, not compared".to_owned()];
        let report = ComparedReport {
            not_compared: &not_compared,
            ..comparison(&[], 1)
        };
        let expected = "0 findings new or worse than main (0123456789)\n1 file in Git LFS not compared\n\
                        src/big.cpp: larger than 10 MB, not compared\nmeasured 100% of the code lines\n";
        assert_eq!(comparison_text(&report), expected);
    }

    #[test]
    fn files_in_git_lfs_are_counted_before_the_measured_code() {
        let expected = "0 findings new or worse than main (0123456789)\n2 files in Git LFS not compared\n\
                        measured 100% of the code lines\n";
        assert_eq!(comparison_text(&comparison(&[], 2)), expected);
    }
}
