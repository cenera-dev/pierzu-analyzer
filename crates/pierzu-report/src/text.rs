use crate::Analysis;
use pierzu_core::{BEST_SCORE, Comparison};
use std::fmt::Write;

/// One line per finding (`file:line: Severity METRIC unit: message`), the health of each file below 100, then a
/// summary line, the number of suppressed findings when there are any, the project's health, and the ratchet's
/// verdict when there is a baseline.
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
    let whose = if analysis.scoped { "project " } else { "" };
    let _ = writeln!(out, "{whose}health {}/{BEST_SCORE}", analysis.health.score);
    if let Some(comparison) = analysis.ratchet {
        ratchet(&mut out, comparison);
    }
    out
}

fn ratchet(out: &mut String, comparison: &Comparison) {
    let _ = writeln!(
        out,
        "ratchet: {} new, {} worse, {} improved, {} fixed",
        comparison.new.len(),
        comparison.worse.len(),
        comparison.improved.len(),
        comparison.fixed.len()
    );
    for (kind, changes) in [
        ("new", &comparison.new),
        ("worse", &comparison.worse),
        ("improved", &comparison.improved),
    ] {
        for change in changes {
            let was = change
                .baseline_value
                .map(|value| format!("{value} -> "))
                .unwrap_or_default();
            let _ = write!(
                out,
                "  {kind}: {}:{} {} {}: {was}{}",
                change.file, change.line, change.metric, change.unit, change.value
            );
            if !change.fails && kind != "improved" {
                out.push_str(" (does not fail: see the notices)");
            }
            out.push('\n');
        }
    }
    for entry in &comparison.fixed {
        let _ = writeln!(
            out,
            "  fixed: {} {} {}: {}",
            entry.file, entry.metric, entry.unit, entry.value
        );
    }
    for change in &comparison.version_changes {
        let since = change
            .baseline_version
            .map_or("is not in the baseline".to_owned(), |version| {
                format!("changed from version {version} to {}", change.version)
            });
        let _ = writeln!(
            out,
            "  notice: {} {since}: its findings are compared but never fail; re-baseline with `pierzu baseline .`",
            change.metric
        );
    }
    for file in &comparison.unmeasured_in_baseline {
        let _ = writeln!(
            out,
            "  notice: {file} could not be fully analyzed at the base: its new and worse findings never fail"
        );
    }
    let verdict = if comparison.passed() {
        "passed"
    } else {
        "failed"
    };
    let _ = writeln!(out, "ratchet {verdict}");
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
    fn ends_with_the_ratchet_verdict() {
        let comparison = sample::comparison();
        let one_file = Health::new([(RepoPath::new("a.rs").unwrap(), 3)], &[]);
        let analysis = Analysis {
            suppressed: 0,
            ratchet: Some(&comparison),
            scoped: true,
            ..sample::analysis(&[], &one_file)
        };
        insta::assert_snapshot!(text(&analysis));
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
