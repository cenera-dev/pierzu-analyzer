use crate::Analysis;
use pierzu_core::BEST_SCORE;
use std::fmt::Write;

/// One line per finding (`file:line: Severity METRIC unit: message`), the health of each file below 100, then a
/// summary line, the number of suppressed findings when there are any, and the
/// project's health.
pub fn text(analysis: &Analysis) -> String {
    let mut out = String::new();
    for finding in analysis.findings {
        let _ = writeln!(
            out,
            "{}:{}: {} {} {}: {}",
            finding.file(),
            finding.line(),
            finding.severity().as_str(),
            finding.metric(),
            finding.unit(),
            finding.message()
        );
    }
    file_health(&mut out, analysis);
    let tally = analysis.tally();
    let _ = writeln!(
        out,
        "{} ({}, {}, {} info) in {}",
        counted(analysis.findings.len(), "finding"),
        counted(tally.errors, "error"),
        counted(tally.warnings, "warning"),
        tally.info,
        counted(analysis.health.files.len(), "file"),
    );
    if analysis.suppressed > 0 {
        let _ = writeln!(
            out,
            "{} suppressed",
            counted(analysis.suppressed, "finding")
        );
    }
    let _ = writeln!(out, "health {}/{BEST_SCORE}", analysis.health.score);
    out
}

fn file_health(out: &mut String, analysis: &Analysis) {
    for file in &analysis.health.files {
        if file.score < BEST_SCORE {
            let _ = writeln!(out, "{}: health {}/{BEST_SCORE}", file.file, file.score);
        }
    }
}

fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample;
    use pierzu_core::{Health, RepoPath};

    #[test]
    fn lists_findings_then_a_summary() {
        let findings = sample::findings();
        let health = sample::health(&findings);
        insta::assert_snapshot!(text(&sample::analysis(&findings, &health)));
    }

    #[test]
    fn no_findings_is_the_summary_and_full_health() {
        let one_file = Health::new([(RepoPath::new("a.rs").unwrap(), 3)], &[]);
        let analysis = Analysis {
            suppressed: 0,
            ..sample::analysis(&[], &one_file)
        };
        assert_eq!(
            text(&analysis),
            "0 findings (0 errors, 0 warnings, 0 info) in 1 file\nhealth 100/100\n"
        );
    }
}
