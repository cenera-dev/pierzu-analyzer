//! Inline suppressions: a `// pierzu-ignore <metric>[,<metric>]: <reason>` comment silences those metrics on the code
//! right below it.

use crate::engine::sort_findings;
use crate::{
    AnalyzedFile, Finding, FindingBasics, Location, Occurrence, PARSE_ERROR, Severity, Unit,
    UnitKind,
};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;

/// Reported for a `pierzu-ignore` comment that suppresses nothing or names an unknown metric.
const BAD_SUPPRESSION: &str = "suppression_problem";
const BAD_SUPPRESSION_VERSION: u32 = 2;
const MISTAKE_HINT: &str = "Correct the `pierzu-ignore` comment: give a metric name and a reason.";
const UNUSED_HINT: &str = "Remove the comment, or move it to the finding it is for.";

/// The findings Pierzu reports itself rather than through a metric.
pub const BUILT_IN_METRICS: [&str; 2] = [PARSE_ERROR, BAD_SUPPRESSION];

/// What a suppression comment starts with.
pub const SUPPRESSION_MARKER: &str = "pierzu-ignore";

/// A line comment whose text starts with `pierzu-ignore`, as the language found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuppressionComment {
    /// 1-based.
    pub line: usize,
    /// The comment's text after its comment marker (`//`).
    pub text: String,
    /// Nothing but whitespace before the comment on its line.
    pub own_line: bool,
    /// The lines of the code it suppresses: the statement, expression or item starting on the first line below
    /// the comment and the comments right under it (other suppressions, doc comments). `None` when a blank line
    /// or the end of a block comes first.
    pub code_lines: Option<RangeInclusive<usize>>,
    /// The metrics it names, or why it suppresses nothing.
    metrics: Result<Vec<String>, &'static str>,
}

impl SuppressionComment {
    /// `None` when `text` (a line comment's text after its marker) is not a `pierzu-ignore` comment.
    pub fn new(
        line: usize,
        text: &str,
        own_line: bool,
        code_lines: Option<RangeInclusive<usize>>,
    ) -> Option<Self> {
        let text = text.trim();
        let directive = text.strip_prefix(SUPPRESSION_MARKER)?;
        let ends_marker = directive
            .chars()
            .next()
            .is_none_or(|next| next.is_whitespace() || next == ':');
        ends_marker.then(|| Self {
            line,
            text: text.to_owned(),
            own_line,
            code_lines,
            metrics: parse_directive(directive, own_line),
        })
    }

    /// Whether it covers `finding`, whose unit is `unit`. A function starting on the code below is covered
    /// whole; a function starting further down (a method of the `impl` or class below, a nested function) is
    /// not; anything else is covered on the lines from the comment to the end of the code below.
    fn covers(&self, finding: &Finding, unit: Option<&Unit>) -> bool {
        let (Some(code), Ok(ids)) = (&self.code_lines, &self.metrics) else {
            return false;
        };
        let in_place = match unit.filter(|unit| unit.kind == UnitKind::Function) {
            Some(function) if (function.start_line..=function.name_line).contains(code.start()) => {
                true
            }
            Some(function) if function.start_line > *code.start() => false,
            _ => (self.line + 1..=*code.end()).contains(&finding.line()),
        };
        in_place && ids.iter().any(|id| id == finding.metric())
    }
}

/// `directive` is what follows the marker.
fn parse_directive(directive: &str, own_line: bool) -> Result<Vec<String>, &'static str> {
    if !own_line {
        return Err("a suppression must be on its own line, directly above the code");
    }
    let (ids, reason) = directive.split_once(':').unwrap_or((directive, ""));
    let ids: Vec<String> = ids
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    if ids.is_empty() {
        Err(
            "a suppression must name the metrics it suppresses: `// pierzu-ignore <metric>: <reason>`",
        )
    } else if reason.trim().is_empty() {
        Err("a suppression needs a reason: `// pierzu-ignore <metric>: <reason>`")
    } else {
        Ok(ids)
    }
}

/// The metric IDs suppressions may name: every metric Pierzu has, and those this run measures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetricIds {
    known: BTreeSet<&'static str>,
    enabled: BTreeSet<&'static str>,
}

impl MetricIds {
    /// `known` and `enabled` metric IDs; the built-in findings are both.
    pub fn new(
        known: impl IntoIterator<Item = &'static str>,
        enabled: impl IntoIterator<Item = &'static str>,
    ) -> Self {
        Self {
            known: known.into_iter().chain(BUILT_IN_METRICS).collect(),
            enabled: enabled.into_iter().chain(BUILT_IN_METRICS).collect(),
        }
    }

    /// Suppression problems are found after suppressing, so naming them has no effect.
    fn suppressible(&self) -> Vec<&'static str> {
        self.known
            .iter()
            .copied()
            .filter(|id| *id != BAD_SUPPRESSION)
            .collect()
    }
}

/// Findings after inline suppressions.
#[derive(Debug, Clone, PartialEq)]
pub struct Suppressed {
    /// The findings no suppression covers, plus a `suppression_problem` per problem suppression: a Warning when it is
    /// malformed, misplaced or names an unknown metric, an Info when it is well formed but covers no finding of
    /// an enabled metric. In the engine's order.
    pub findings: Vec<Finding>,
    /// How many findings suppressions removed.
    pub suppressed: usize,
}

/// Applies the suppression comments of `files` (sorted by path, as loaded) to `findings` (see
/// [`SuppressionComment::code_lines`] for what each covers). Findings outside `files` are kept.
pub fn apply_suppressions(
    files: &[AnalyzedFile],
    mut findings: Vec<Finding>,
    metrics: &MetricIds,
) -> Suppressed {
    let mut used: Vec<Vec<bool>> = files
        .iter()
        .map(|file| vec![false; file.suppression_comments().len()])
        .collect();
    let found = findings.len();
    findings.retain(|finding| !suppress(files, finding, &mut used));
    let suppressed = found - findings.len();
    let problems: Vec<Finding> = files
        .iter()
        .zip(&used)
        .flat_map(|(file, used)| problem_suppressions(file, metrics, used))
        .collect();
    if !problems.is_empty() {
        findings.extend(problems);
        sort_findings(&mut findings);
    }
    Suppressed {
        findings,
        suppressed,
    }
}

/// Whether a suppression covers `finding`; marks every one that does in `used`.
fn suppress(files: &[AnalyzedFile], finding: &Finding, used: &mut [Vec<bool>]) -> bool {
    let Some(index) = AnalyzedFile::position(files, finding.file()) else {
        return false;
    };
    let file = &files[index];
    if file.suppression_comments().is_empty() {
        return false;
    }
    let unit = file.unit_named(finding.unit());
    let mut covered = false;
    for (comment, used) in file.suppression_comments().iter().zip(&mut used[index]) {
        if comment.covers(finding, unit) {
            *used = true;
            covered = true;
        }
    }
    covered
}

/// A suppression that deserves a `suppression_problem`.
struct Problem {
    line: usize,
    /// Unused suppressions are numbered apart, so adding or removing one never renumbers the mistakes with the same
    /// text.
    key: String,
    severity: Severity,
    message: String,
    hint: &'static str,
}

impl Problem {
    fn of(comment: &SuppressionComment, metrics: &MetricIds, was_used: bool) -> Option<Self> {
        let ids = match &comment.metrics {
            Err(problem) => return Some(Self::mistake(comment, (*problem).to_owned())),
            Ok(ids) => ids,
        };
        let unknown: Vec<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| !metrics.known.contains(id))
            .collect();
        if !unknown.is_empty() {
            let plural = if unknown.len() == 1 { "" } else { "s" };
            let message = format!(
                "unknown metric{plural} {}; the metric names are {}",
                unknown.join(", "),
                metrics.suppressible().join(", ")
            );
            return Some(Self::mistake(comment, message));
        }
        let enabled: Vec<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| metrics.enabled.contains(id))
            .collect();
        (!was_used && !enabled.is_empty()).then(|| Self {
            line: comment.line,
            key: format!("unused {}", comment.text),
            severity: Severity::Info,
            message: format!(
                "suppresses nothing: no {} finding on the code below",
                enabled.join(", ")
            ),
            hint: UNUSED_HINT,
        })
    }

    fn mistake(comment: &SuppressionComment, message: String) -> Self {
        Self {
            line: comment.line,
            key: comment.text.clone(),
            severity: Severity::Warning,
            message,
            hint: MISTAKE_HINT,
        }
    }
}

/// The finding it suppresses may be in the code that was not measured, which can start on the line above.
fn covers_unreadable_code(file: &AnalyzedFile, comment: &SuppressionComment) -> bool {
    let end = comment
        .code_lines
        .as_ref()
        .map_or(comment.line, |code| *code.end());
    let parsed = file.parsed();
    parsed.has_unreadable_lines(&(comment.line - 1..=end))
        || parsed.has_swallowed_lines(&(comment.line..=end))
}

/// A `suppression_problem` for each problem suppression of `file`; `used` says which covered a finding.
fn problem_suppressions(file: &AnalyzedFile, metrics: &MetricIds, used: &[bool]) -> Vec<Finding> {
    let mut per_unit: BTreeMap<&str, (&Unit, Vec<Problem>)> = BTreeMap::new();
    for (comment, &used) in file.suppression_comments().iter().zip(used) {
        let used = used || covers_unreadable_code(file, comment);
        let Some(problem) = Problem::of(comment, metrics, used) else {
            continue;
        };
        if let Some(unit) = innermost_unit(file, comment.line) {
            per_unit
                .entry(unit.name.as_str())
                .or_insert_with(|| (unit, Vec::new()))
                .1
                .push(problem);
        }
    }
    let mut findings = Vec::new();
    for (unit, problems) in per_unit.into_values() {
        let occurrences = Occurrence::number(problems.iter().map(|problem| &problem.key));
        for (problem, occurrence) in problems.into_iter().zip(&occurrences) {
            let location = Location {
                line: problem.line,
                ..file.location(unit)
            };
            findings.push(
                Finding::presence(
                    FindingBasics {
                        metric: BAD_SUPPRESSION,
                        metric_version: BAD_SUPPRESSION_VERSION,
                        location,
                        severity: problem.severity,
                        message: problem.message,
                    },
                    occurrence,
                )
                .with_hint(problem.hint),
            );
        }
    }
    findings
}

/// The function unit around `line` that starts last (nested functions start inside their parent), else the file.
fn innermost_unit(file: &AnalyzedFile, line: usize) -> Option<&Unit> {
    file.units()
        .iter()
        .filter(|unit| {
            unit.kind == UnitKind::Function && (unit.start_line..=unit.end_line).contains(&line)
        })
        .max_by_key(|unit| unit.start_line)
        .or_else(|| file.file_unit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ParsedFile, RepoPath};
    use std::path::PathBuf;

    /// A comment alone on `line`, right above one line of code.
    fn comment(line: usize, text: &str) -> SuppressionComment {
        above(line, text, line + 1..=line + 1)
    }

    fn above(line: usize, text: &str, code_lines: RangeInclusive<usize>) -> SuppressionComment {
        SuppressionComment::new(line, text, true, Some(code_lines)).unwrap()
    }

    #[test]
    fn only_pierzu_ignore_comments_are_suppressions() {
        let new = |text| SuppressionComment::new(1, text, true, Some(2..=2));
        assert!(new(" pierzu-ignore cyclomatic_complexity: r").is_some());
        assert!(new("pierzu-ignore: r").is_some());
        assert!(new(" pierzu-ignore").is_some());
        assert!(new(" pierzu-ignored cyclomatic_complexity: r").is_none());
        assert!(new(" see pierzu-ignore").is_none());
        assert!(new(" TODO").is_none());
    }

    #[test]
    fn names_one_or_more_metrics_and_a_reason() {
        let ids = |text| comment(1, text).metrics;
        let named = |list: &[&str]| Ok(list.iter().map(|id| id.to_string()).collect());
        assert_eq!(
            ids(" pierzu-ignore cyclomatic_complexity: legacy"),
            named(&["cyclomatic_complexity"])
        );
        assert_eq!(
            ids(" pierzu-ignore cyclomatic_complexity, panicking_shortcuts:needed"),
            named(&["cyclomatic_complexity", "panicking_shortcuts"])
        );
        assert_eq!(
            ids(" pierzu-ignore cyclomatic_complexity,panicking_shortcuts : a: b"),
            named(&["cyclomatic_complexity", "panicking_shortcuts"])
        );
    }

    #[test]
    fn a_missing_reason_or_metric_is_a_problem() {
        for text in [
            " pierzu-ignore cyclomatic_complexity",
            " pierzu-ignore cyclomatic_complexity:",
            " pierzu-ignore cyclomatic_complexity:   ",
        ] {
            let problem = comment(1, text).metrics.unwrap_err();
            assert!(problem.contains("needs a reason"), "{text}: {problem}");
        }
        for text in [" pierzu-ignore: because", " pierzu-ignore"] {
            let problem = comment(1, text).metrics.unwrap_err();
            assert!(
                problem.contains("must name the metrics"),
                "{text}: {problem}"
            );
        }
    }

    #[test]
    fn a_comment_after_code_is_a_problem() {
        let trailing = SuppressionComment::new(
            3,
            " pierzu-ignore panicking_shortcuts: ok",
            false,
            Some(4..=4),
        )
        .unwrap();
        assert!(trailing.metrics.unwrap_err().contains("on its own line"));
    }

    const SOURCE: &str = "fn a() {}\n";

    /// Function units `a` (line 2), `b` (lines 4-12, name on 6), `c` (lines 7-15) and `d` (line 20), and
    /// `comments`. The units' lines need not match the source.
    fn file(comments: Vec<SuppressionComment>) -> AnalyzedFile {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(SOURCE, None).unwrap();
        let parsed = ParsedFile::new(PathBuf::from("src/a.rs"), "rust", SOURCE.to_owned(), tree);
        let function = |name: &str, start_line, name_line, end_line| Unit {
            kind: UnitKind::Function,
            name: name.to_owned(),
            start_line,
            end_line,
            name_line,
            bytes: 0..0,
            node_bytes: 0..0,
            is_test: false,
        };
        let units = vec![
            Unit::file("crate".to_owned(), &parsed),
            function("a", 2, 2, 2),
            function("b", 4, 6, 12),
            function("c", 7, 7, 15),
            function("d", 20, 20, 20),
        ];
        AnalyzedFile::new(RepoPath::new("src/a.rs").unwrap(), parsed, units)
            .with_suppression_comments(comments)
    }

    fn finding(metric: &'static str, unit: &str, line: usize) -> Finding {
        let location = Location {
            unit: unit.to_owned(),
            file: RepoPath::new("src/a.rs").unwrap(),
            line,
        };
        Finding::measured(
            FindingBasics {
                metric,
                metric_version: 1,
                location,
                severity: Severity::Warning,
                message: String::new(),
            },
            "",
            12.0,
            Some(10.0),
        )
    }

    /// `exact_clones` is known but disabled.
    fn metrics() -> MetricIds {
        let enabled = [
            "cyclomatic_complexity",
            "cognitive_complexity",
            "panicking_shortcuts",
            "stubs",
        ];
        MetricIds::new(enabled.into_iter().chain(["exact_clones"]), enabled)
    }

    fn apply(files: &[AnalyzedFile], findings: Vec<Finding>) -> Suppressed {
        apply_suppressions(files, findings, &metrics())
    }

    fn kept(suppressed: &Suppressed) -> Vec<(&str, &str, usize, Severity)> {
        suppressed
            .findings
            .iter()
            .map(|finding| {
                let (metric, unit) = (finding.metric(), finding.unit());
                (metric, unit, finding.line(), finding.severity())
            })
            .collect()
    }

    const WARNING: Severity = Severity::Warning;
    const INFO: Severity = Severity::Info;

    #[test]
    fn suppresses_the_named_metrics_on_the_code_below() {
        let files = [file(vec![
            comment(1, " pierzu-ignore cyclomatic_complexity: legacy parser"),
            comment(
                19,
                " pierzu-ignore cyclomatic_complexity, panicking_shortcuts: generated by hand",
            ),
        ])];
        let findings = vec![
            finding("cyclomatic_complexity", "a", 2),
            finding("cognitive_complexity", "a", 2),
            finding("cyclomatic_complexity", "d", 20),
            finding("panicking_shortcuts", "d", 20),
            finding("cyclomatic_complexity", "c", 7),
        ];
        let result = apply(&files, findings);
        assert_eq!(result.suppressed, 3);
        assert_eq!(
            kept(&result),
            [
                ("cognitive_complexity", "a", 2, WARNING),
                ("cyclomatic_complexity", "c", 7, WARNING)
            ]
        );
    }

    #[test]
    fn covers_the_whole_function_below_but_not_the_functions_inside_it() {
        let files = [file(vec![above(
            3,
            " pierzu-ignore panicking_shortcuts: r",
            4..=12,
        )])];
        let findings = vec![
            finding("panicking_shortcuts", "b", 6),
            finding("panicking_shortcuts", "b", 11),
            finding("panicking_shortcuts", "c", 8),
        ];
        let result = apply(&files, findings);
        assert_eq!(result.suppressed, 2);
        assert_eq!(kept(&result), [("panicking_shortcuts", "c", 8, WARNING)]);
    }

    #[test]
    fn a_suppression_between_attribute_and_name_covers_the_whole_function() {
        let files = [file(vec![comment(
            5,
            " pierzu-ignore panicking_shortcuts: checked above",
        )])];
        let result = apply(&files, vec![finding("panicking_shortcuts", "b", 9)]);
        assert_eq!(result.suppressed, 1);
        assert!(result.findings.is_empty());
    }

    #[test]
    fn covers_every_line_of_a_statement_split_over_lines() {
        let files = [file(vec![above(
            8,
            " pierzu-ignore panicking_shortcuts: r",
            9..=10,
        )])];
        let findings = vec![
            finding("panicking_shortcuts", "c", 10),
            finding("panicking_shortcuts", "c", 11),
        ];
        let result = apply(&files, findings);
        assert_eq!(result.suppressed, 1);
        assert_eq!(kept(&result), [("panicking_shortcuts", "c", 11, WARNING)]);
    }

    #[test]
    fn above_an_impl_or_class_covers_the_item_but_not_its_methods() {
        let files = [file(vec![above(
            6,
            " pierzu-ignore panicking_shortcuts, cyclomatic_complexity: r",
            7..=16,
        )])];
        let findings = vec![
            finding("panicking_shortcuts", "crate", 7),
            finding("cyclomatic_complexity", "c", 7),
        ];
        let result = apply(&files, findings);
        assert_eq!(result.suppressed, 2);
        let impl_below = [file(vec![above(
            16,
            " pierzu-ignore panicking_shortcuts: r",
            17..=21,
        )])];
        let result = apply(&impl_below, vec![finding("panicking_shortcuts", "d", 20)]);
        assert_eq!(result.suppressed, 0);
    }

    #[test]
    fn covers_findings_on_the_comments_between_it_and_the_code() {
        let files = [file(vec![above(1, " pierzu-ignore stubs: tracked", 3..=3)])];
        let findings = vec![finding("stubs", "crate", 2), finding("stubs", "crate", 4)];
        let result = apply(&files, findings);
        assert_eq!(result.suppressed, 1);
        assert_eq!(kept(&result), [("stubs", "crate", 4, WARNING)]);
    }

    #[test]
    fn stacked_suppressions_cover_the_same_code() {
        let files = [file(vec![
            above(18, " pierzu-ignore cyclomatic_complexity: one", 20..=20),
            above(19, " pierzu-ignore panicking_shortcuts: two", 20..=20),
        ])];
        let findings = vec![
            finding("cyclomatic_complexity", "d", 20),
            finding("panicking_shortcuts", "d", 20),
        ];
        let result = apply(&files, findings);
        assert_eq!(result.suppressed, 2);
        assert!(result.findings.is_empty());
    }

    #[test]
    fn a_suppression_that_covers_nothing_is_an_info_unless_its_metrics_are_disabled() {
        let above_blank_line = SuppressionComment::new(
            3,
            " pierzu-ignore cyclomatic_complexity: too far",
            true,
            None,
        )
        .unwrap();
        let files = [file(vec![
            above_blank_line,
            comment(16, " pierzu-ignore exact_clones, panicking_shortcuts: r"),
            comment(17, " pierzu-ignore exact_clones: disabled"),
        ])];
        let result = apply(&files, vec![finding("cyclomatic_complexity", "d", 20)]);
        assert_eq!(result.suppressed, 0);
        assert_eq!(
            kept(&result),
            [
                ("suppression_problem", "crate", 3, INFO),
                ("suppression_problem", "crate", 16, INFO),
                ("cyclomatic_complexity", "d", 20, WARNING)
            ]
        );
        assert_eq!(
            result.findings[1].message(),
            "suppresses nothing: no panicking_shortcuts finding on the code below"
        );
    }

    #[test]
    fn an_unknown_metric_is_a_warning() {
        let files = [file(vec![
            comment(
                1,
                " pierzu-ignore cyclomatic-complexity, cognitive_complexity: typo",
            ),
            comment(19, " pierzu-ignore no_such_metric, other_metric: typos"),
        ])];
        let result = apply(&files, vec![finding("cognitive_complexity", "a", 2)]);
        assert_eq!(result.suppressed, 1);
        let messages: Vec<_> = result.findings.iter().map(Finding::message).collect();
        let known = "the metric names are cognitive_complexity, \
                     cyclomatic_complexity, exact_clones, \
                     panicking_shortcuts, stubs, unreadable_code";
        assert_eq!(
            messages,
            [
                format!("unknown metric cyclomatic-complexity; {known}"),
                format!("unknown metrics no_such_metric, other_metric; {known}")
            ]
        );
        assert!(result.findings.iter().all(|f| f.severity() == WARNING));
    }

    #[test]
    fn a_bad_suppression_is_a_warning_and_suppresses_nothing() {
        let trailing = SuppressionComment::new(
            7,
            " pierzu-ignore cyclomatic_complexity: same line",
            false,
            Some(8..=8),
        )
        .unwrap();
        let files = [file(vec![
            comment(1, " pierzu-ignore cyclomatic_complexity"),
            trailing,
        ])];
        let result = apply(&files, vec![finding("cyclomatic_complexity", "a", 2)]);
        assert_eq!(result.suppressed, 0);
        assert_eq!(
            kept(&result),
            [
                ("suppression_problem", "crate", 1, WARNING),
                ("cyclomatic_complexity", "a", 2, WARNING),
                ("suppression_problem", "c", 7, WARNING)
            ]
        );
    }

    #[test]
    fn identical_bad_suppressions_in_a_unit_get_distinct_fingerprints() {
        let files = [file(vec![
            comment(1, " pierzu-ignore X"),
            comment(17, " pierzu-ignore X"),
        ])];
        let result = apply(&files, Vec::new());
        assert_eq!(result.findings.len(), 2);
        assert_ne!(
            result.findings[0].fingerprint(),
            result.findings[1].fingerprint()
        );
    }

    #[test]
    fn an_unused_suppression_has_its_own_fingerprint() {
        let text = " pierzu-ignore panicking_shortcuts: r";
        let trailing = SuppressionComment::new(17, text, false, None).unwrap();
        let result = apply(
            &[file(vec![comment(1, text), trailing.clone()])],
            Vec::new(),
        );
        let alone = apply(&[file(vec![trailing])], Vec::new());
        let [unused, misplaced] = &result.findings[..] else {
            panic!("{:?}", result.findings);
        };
        assert_eq!((unused.severity(), misplaced.severity()), (INFO, WARNING));
        assert_ne!(unused.fingerprint(), misplaced.fingerprint());
        assert_eq!(misplaced.fingerprint(), alone.findings[0].fingerprint());
    }
}
