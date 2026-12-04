use crate::coverage::coverage_rows;
use crate::terminal::{Entry, FileGroup, Row, group_by_file, write_groups, write_summary};
use crate::{Analysis, counted};
use std::collections::HashMap;
use std::fmt::Write;

/// The findings under their file, with the health of a file below 100, then a summary: the project's health, the
/// findings and files counted, and what was measured.
pub fn text(analysis: &Analysis) -> String {
    let mut out = String::new();
    write_groups(&mut out, file_groups(analysis));
    let tally = analysis.tally();
    let mut findings = format!(
        "{} ({}, {}, {} info)",
        analysis.findings.len(),
        counted(tally.errors, "error"),
        counted(tally.warnings, "warning"),
        tally.info,
    );
    if analysis.suppressed > 0 {
        let _ = write!(findings, ", {} suppressed", analysis.suppressed);
    }
    let mut rows = vec![
        Row::health(analysis.health.score),
        Row::new("findings", findings),
        Row::new("files", analysis.health.files.len().to_string()),
    ];
    rows.extend(coverage_rows(
        analysis.measured,
        analysis.export_macros,
        analysis.configuration,
    ));
    write_summary(&mut out, &rows);
    out
}

fn file_groups(analysis: &Analysis) -> Vec<FileGroup> {
    let scores: HashMap<&str, u32> = analysis
        .health
        .files
        .iter()
        .map(|file| (file.file.as_str(), file.score))
        .collect();
    let entries = analysis
        .findings
        .iter()
        .map(|finding| (finding.file().as_str(), Entry::of(finding)));
    group_by_file(entries, |file| scores.get(file).copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use crate::terminal::without_colour;
    use pierzu_core::{Health, RepoPath};

    #[test]
    fn lists_findings_then_a_summary() {
        let findings = sample::findings();
        let health = sample::health(&findings);
        let report = text(&sample::analysis(&findings, &health));
        insta::assert_snapshot!(without_colour(&report));
    }

    #[test]
    fn no_findings_is_the_summary_and_full_health() {
        let one_file = Health::new([(RepoPath::new("a.rs").unwrap(), 3)], &[]);
        let analysis = Analysis {
            suppressed: 0,
            ..sample::analysis(&[], &one_file)
        };
        let expected = "health    100/100\nfindings  0 (0 errors, 0 warnings, 0 info)\nfiles     1\nmeasured  100% of the code lines\n";
        assert_eq!(without_colour(&text(&analysis)), expected);
    }
}
