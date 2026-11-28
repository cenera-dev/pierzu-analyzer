use crate::{Analysis, severity_name};
use std::fmt::Write;

/// One line per finding (`file:line: Severity METRIC unit: message`), then a summary line.
pub fn text(analysis: &Analysis) -> String {
    let mut out = String::new();
    for finding in analysis.findings {
        let _ = writeln!(
            out,
            "{}:{}: {} {} {}: {}",
            finding.file(),
            finding.line(),
            severity_name(finding.severity()),
            finding.metric(),
            finding.unit(),
            finding.message()
        );
    }
    let tally = analysis.tally();
    let _ = writeln!(
        out,
        "{} ({}, {}, {} info) in {}",
        counted(analysis.findings.len(), "finding"),
        counted(tally.errors, "error"),
        counted(tally.warnings, "warning"),
        tally.info,
        counted(analysis.files, "file"),
    );
    out
}

fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;

    #[test]
    fn lists_findings_then_a_summary() {
        let findings = sample::findings();
        insta::assert_snapshot!(text(&sample::analysis(&findings)));
    }

    #[test]
    fn no_findings_is_just_the_summary() {
        assert_eq!(
            text(&Analysis {
                tool_version: "0",
                files: 1,
                findings: &[],
                skipped: &[],
            }),
            "0 findings (0 errors, 0 warnings, 0 info) in 1 file\n"
        );
    }
}
