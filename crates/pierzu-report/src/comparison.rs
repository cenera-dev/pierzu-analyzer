use crate::coverage::coverage_rows;
use crate::terminal::{Entry, FileGroup, Label, Row, group_by_file, write_groups, write_summary};
use crate::{ConfigurationEffect, Measured, counted};
use pierzu_core::{Regression, Status};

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

/// The regressions and the changes that a person has to look at under their file, then a summary: with what the change
/// is compared, what it makes new or worse, and what was measured.
pub fn comparison_text(report: &ComparedReport) -> String {
    let mut out = String::new();
    write_groups(&mut out, file_groups(report));
    let failing = report.regressions.iter().filter(|one| one.fails()).count();
    let others = report.regressions.len() - failing;
    let base = report.base.get(..SHORT_ID).unwrap_or(report.base);
    let mut rows = vec![
        Row::new("compared with", format!("{} ({base})", report.reference)),
        Row::count("new or worse", failing, counted(failing, "finding")),
    ];
    if others > 0 {
        rows.push(Row::new("information", counted(others, "finding")));
    }
    if !report.needs_human.is_empty() {
        let count = report.needs_human.len();
        let text = format!("{} that a person has to look at", counted(count, "change"));
        rows.push(Row::count("review", count, text));
    }
    rows.extend(not_compared_rows(report));
    rows.extend(coverage_rows(
        report.measured,
        report.export_macros,
        report.configuration,
    ));
    write_summary(&mut out, &rows);
    out
}

fn file_groups(report: &ComparedReport) -> Vec<FileGroup> {
    let regressions = report.regressions.iter().map(|regression| {
        let finding = regression.finding();
        let entry = Entry {
            change: Some(what_changed(regression)),
            hint: finding.hint(),
            ..Entry::of(finding)
        };
        (finding.file().as_str(), entry)
    });
    let for_a_person = report.needs_human.iter().map(|change| {
        let entry = Entry {
            line: change.line,
            label: Label::Review,
            rule: change.kind.to_owned(),
            unit: String::new(),
            change: None,
            message: change.message.clone(),
            hint: None,
        };
        (change.file.as_str(), entry)
    });
    group_by_file(regressions.chain(for_a_person), |_| None)
}

/// The files in Git LFS, then each file over a safety limit, on rows of their own.
fn not_compared_rows(report: &ComparedReport) -> Vec<Row> {
    let in_git_lfs = (report.files_in_git_lfs > 0)
        .then(|| format!("{} in Git LFS", counted(report.files_in_git_lfs, "file")));
    let texts = in_git_lfs
        .into_iter()
        .chain(report.not_compared.iter().cloned());
    texts
        .enumerate()
        .map(|(at, text)| Row::new(if at == 0 { "not compared" } else { "" }, text))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::comparison;
    use crate::terminal::without_colour;

    #[test]
    fn no_regression_is_only_the_summary() {
        let expected = "compared with  main (0123456789)\nnew or worse   0 findings\nmeasured       100% of the code lines\n";
        assert_eq!(
            without_colour(&comparison_text(&comparison(&[], 0))),
            expected
        );
    }

    #[test]
    fn files_over_a_limit_are_named_after_those_in_git_lfs() {
        let not_compared = ["src/big.cpp: larger than 10 MB, not compared".to_owned()];
        let report = ComparedReport {
            not_compared: &not_compared,
            ..comparison(&[], 1)
        };
        let expected = "compared with  main (0123456789)\nnew or worse   0 findings\nnot compared   1 file in Git LFS\n\
                        \x20              src/big.cpp: larger than 10 MB, not compared\nmeasured       100% of the code lines\n";
        assert_eq!(without_colour(&comparison_text(&report)), expected);
    }

    #[test]
    fn a_change_for_a_person_is_under_its_file_in_path_order() {
        let needs_human = [
            NeedsHuman {
                kind: "fewer_assertions",
                file: "src/cart.rs".to_owned(),
                line: 8,
                message: "test `sums`: 2 assertions before, 1 now".to_owned(),
            },
            NeedsHuman {
                kind: "configuration",
                file: "pierzu.toml".to_owned(),
                line: 0,
                message: "it changed".to_owned(),
            },
        ];
        let expected = "pierzu.toml\n\
                        \x20 -  review  configuration\n\
                        \x20    it changed\n\n\
                        src/cart.rs\n\
                        \x20 8  review  fewer_assertions\n\
                        \x20    test `sums`: 2 assertions before, 1 now\n\n";
        let text = without_colour(&comparison_text(&comparison(&needs_human, 0)));
        assert!(text.starts_with(expected), "{text}");
        assert!(
            text.contains("\nreview         2 changes that a person has to look at\n"),
            "{text}"
        );
    }
}
