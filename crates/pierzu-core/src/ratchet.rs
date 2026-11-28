//! The ratchet: comparing findings with a baseline, so a change may keep or reduce old problems but not add new
//! ones or make old ones worse.

use crate::baseline::accepted;
use crate::{Baseline, BaselineEntry, Finding};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// A current finding compared with the baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub fingerprint: String,
    pub metric: &'static str,
    pub file: String,
    pub line: usize,
    pub unit: String,
    pub value: f64,
    /// `None` for a new finding.
    pub baseline_value: Option<f64>,
    /// Whether it fails the ratchet: a new or worse finding whose metric's counting rules didn't change since the
    /// baseline (one whose rules changed is compared but never fails). Never for an improvement.
    pub fails: bool,
}

/// A metric whose version is not the one the baseline was written with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricVersionChange {
    pub metric: String,
    /// `None` when the baseline doesn't know the metric (written by an older Pierzu).
    pub baseline_version: Option<u32>,
    pub version: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// Findings at Warning or above that the baseline doesn't hold.
    pub new: Vec<Change>,
    /// Findings the baseline holds with a lower value.
    pub worse: Vec<Change>,
    /// Findings the baseline holds with a higher value.
    pub improved: Vec<Change>,
    /// Baseline entries no finding at Warning or above matches any more.
    pub fixed: Vec<BaselineEntry>,
    /// Changed metrics with entries or findings in this comparison; re-baselining clears them.
    pub version_changes: Vec<MetricVersionChange>,
    /// Files the baseline could not fully measure (parse errors, unreadable), whose new or worse findings were
    /// excused: the baseline may simply have missed them.
    pub unmeasured_in_baseline: Vec<String>,
}

impl Comparison {
    pub fn passed(&self) -> bool {
        !self
            .new
            .iter()
            .chain(&self.worse)
            .any(|change| change.fails)
    }
}

/// Compares `findings` (in the engine's order) with `baseline`. `versions` holds the current version of every
/// metric. Only the entries `observed` accepts can be fixed: those the run could have found again. New and worse
/// findings in `unmeasured_in_baseline` (files the baseline could not fully measure) never fail.
pub fn compare(
    baseline: &Baseline,
    findings: &[Finding],
    versions: &BTreeMap<String, u32>,
    observed: impl Fn(&BaselineEntry) -> bool,
    unmeasured_in_baseline: &BTreeSet<String>,
) -> Comparison {
    let changed: HashSet<&str> = baseline.changed_metrics(versions).into_iter().collect();
    let entries: HashMap<&str, &BaselineEntry> = baseline
        .entries
        .iter()
        .map(|entry| (entry.fingerprint.as_str(), entry))
        .collect();
    let mut comparison = Comparison::default();
    let mut excused = BTreeSet::new();
    for finding in accepted(findings) {
        let entry = entries.get(finding.fingerprint());
        let unmeasured = unmeasured_in_baseline.contains(finding.file().as_str());
        let change = Change {
            fingerprint: finding.fingerprint().to_owned(),
            metric: finding.metric(),
            file: finding.file().as_str().to_owned(),
            line: finding.line(),
            unit: finding.unit().to_owned(),
            value: finding.value(),
            baseline_value: entry.map(|entry| entry.value),
            fails: !changed.contains(finding.metric()) && !unmeasured,
        };
        let gets_worse = entry.is_none_or(|entry| finding.value() > entry.value);
        if gets_worse && unmeasured {
            excused.insert(change.file.clone());
        }
        match entry {
            None => comparison.new.push(change),
            Some(entry) if finding.value() > entry.value => comparison.worse.push(change),
            Some(entry) if finding.value() < entry.value => comparison.improved.push(Change {
                fails: false,
                ..change
            }),
            Some(_) => {}
        }
    }
    comparison.unmeasured_in_baseline = excused.into_iter().collect();
    comparison.fixed = baseline
        .fixed(findings, &observed)
        .into_iter()
        .cloned()
        .collect();
    let compared: HashSet<&str> = comparison
        .new
        .iter()
        .chain(&comparison.worse)
        .chain(&comparison.improved)
        .map(|change| change.metric)
        .chain(
            baseline
                .entries
                .iter()
                .filter(|entry| observed(entry))
                .map(|entry| entry.metric.as_str()),
        )
        .collect();
    comparison.version_changes = versions
        .iter()
        .filter(|(id, _)| changed.contains(id.as_str()) && compared.contains(id.as_str()))
        .map(|(id, &version)| MetricVersionChange {
            metric: id.clone(),
            baseline_version: baseline.metrics.get(id).copied(),
            version,
        })
        .collect();
    comparison
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FindingBasics, Location, Occurrence, RepoPath, Severity};

    fn cyclomatic(unit: &str, value: f64) -> Finding {
        let severity = if value >= 10.0 {
            Severity::Warning
        } else {
            Severity::Info
        };
        let basics = FindingBasics {
            metric: "CX-01",
            metric_version: 1,
            location: location(unit),
            severity,
            message: String::new(),
        };
        Finding::measured(basics, "", value, Some(10.0))
    }

    fn unwraps(unit: &str, count: usize) -> Vec<Finding> {
        Occurrence::number(vec!["x.unwrap()"; count])
            .iter()
            .map(|occurrence| {
                let basics = FindingBasics {
                    metric: "ER-02",
                    metric_version: 1,
                    location: location(unit),
                    severity: Severity::Warning,
                    message: String::new(),
                };
                Finding::presence(basics, occurrence)
            })
            .collect()
    }

    fn location(unit: &str) -> Location {
        Location {
            unit: unit.to_owned(),
            file: RepoPath::new("src/a.rs").unwrap(),
            line: 3,
        }
    }

    fn versions() -> BTreeMap<String, u32> {
        BTreeMap::from([("CX-01".to_owned(), 1), ("ER-02".to_owned(), 1)])
    }

    fn baseline(findings: &[Finding]) -> Baseline {
        Baseline::new(findings, versions(), "0.1.0", None)
    }

    fn compared(base: &[Finding], head: &[Finding]) -> Comparison {
        compare(
            &baseline(base),
            head,
            &versions(),
            |_| true,
            &BTreeSet::new(),
        )
    }

    fn units(changes: &[Change]) -> Vec<(&str, Option<f64>, f64)> {
        changes
            .iter()
            .map(|change| (change.unit.as_str(), change.baseline_value, change.value))
            .collect()
    }

    /// Each row: findings at the base, findings at the head, then the expected new, worse, improved and fixed
    /// counts and whether the ratchet passes.
    #[test]
    fn follows_the_ratchet_rules() {
        type Row = (Vec<Finding>, Vec<Finding>, [usize; 4], bool);
        let rows: Vec<(&str, Row)> = vec![
            (
                "new finding",
                (vec![], vec![cyclomatic("f", 12.0)], [1, 0, 0, 0], false),
            ),
            (
                "worse",
                (
                    vec![cyclomatic("f", 12.0)],
                    vec![cyclomatic("f", 15.0)],
                    [0, 1, 0, 0],
                    false,
                ),
            ),
            (
                "same",
                (
                    vec![cyclomatic("f", 12.0)],
                    vec![cyclomatic("f", 12.0)],
                    [0, 0, 0, 0],
                    true,
                ),
            ),
            (
                "improved",
                (
                    vec![cyclomatic("f", 15.0)],
                    vec![cyclomatic("f", 12.0)],
                    [0, 0, 1, 0],
                    true,
                ),
            ),
            (
                "fixed below the threshold",
                (
                    vec![cyclomatic("f", 12.0)],
                    vec![cyclomatic("f", 9.0)],
                    [0, 0, 0, 1],
                    true,
                ),
            ),
            ("fixed", (unwraps("f", 1), vec![], [0, 0, 0, 1], true)),
            (
                "one more occurrence",
                (unwraps("f", 2), unwraps("f", 3), [1, 0, 0, 0], false),
            ),
            (
                "renamed unit",
                (
                    vec![cyclomatic("f", 12.0)],
                    vec![cyclomatic("g", 12.0)],
                    [1, 0, 0, 1],
                    false,
                ),
            ),
            (
                "new info only",
                (vec![], vec![cyclomatic("f", 9.0)], [0, 0, 0, 0], true),
            ),
        ];
        for (name, (base, head, [new, worse, improved, fixed], passed)) in rows {
            let result = compared(&base, &head);
            let counts = [
                result.new.len(),
                result.worse.len(),
                result.improved.len(),
                result.fixed.len(),
            ];
            assert_eq!(counts, [new, worse, improved, fixed], "{name}");
            assert_eq!(result.passed(), passed, "{name}");
        }
    }

    #[test]
    fn worse_and_improved_carry_both_values() {
        let worse = compared(&[cyclomatic("f", 12.0)], &[cyclomatic("f", 15.0)]);
        assert_eq!(units(&worse.worse), [("f", Some(12.0), 15.0)]);
        let new = compared(&[], &[cyclomatic("g", 11.0)]);
        assert_eq!(units(&new.new), [("g", None, 11.0)]);
    }

    #[test]
    fn comparing_findings_with_their_own_baseline_finds_no_change() {
        let findings = [vec![cyclomatic("f", 12.0)], unwraps("g", 2)].concat();
        assert_eq!(compared(&findings, &findings), Comparison::default());
    }

    #[test]
    fn only_observed_entries_can_be_fixed() {
        let base = baseline(&[cyclomatic("f", 12.0)]);
        let result = compare(&base, &[], &versions(), |_| false, &BTreeSet::new());
        assert!(result.fixed.is_empty());
    }

    #[test]
    fn a_changed_metric_is_compared_but_never_fails() {
        let mut base = baseline(&[cyclomatic("f", 12.0)]);
        base.metrics.insert("CX-01".to_owned(), 0);
        let head = [cyclomatic("f", 14.0), cyclomatic("g", 11.0)];
        let result = compare(&base, &head, &versions(), |_| true, &BTreeSet::new());
        assert_eq!(result.worse.len(), 1);
        assert_eq!(result.new.len(), 1);
        assert!(result.passed());
        assert_eq!(
            result.version_changes,
            [MetricVersionChange {
                metric: "CX-01".to_owned(),
                baseline_version: Some(0),
                version: 1
            }]
        );
    }

    #[test]
    fn a_metric_the_baseline_does_not_know_never_fails() {
        let mut base = baseline(&[]);
        base.metrics.remove("ER-02");
        let result = compare(
            &base,
            &unwraps("f", 1),
            &versions(),
            |_| true,
            &BTreeSet::new(),
        );
        assert_eq!(result.new.len(), 1);
        assert!(result.passed());
        assert_eq!(result.version_changes[0].baseline_version, None);
    }

    #[test]
    fn findings_in_files_the_baseline_could_not_measure_never_fail() {
        let base = baseline(&[cyclomatic("f", 12.0)]);
        let head = [cyclomatic("f", 14.0), cyclomatic("g", 11.0)];
        let unmeasured = BTreeSet::from(["src/a.rs".to_owned(), "src/z.rs".to_owned()]);
        let result = compare(&base, &head, &versions(), |_| true, &unmeasured);
        assert!(result.passed());
        assert_eq!(result.unmeasured_in_baseline, ["src/a.rs"]);
        assert_eq!((result.new.len(), result.worse.len()), (1, 1));
    }

    #[test]
    fn unrelated_changed_metrics_are_not_mentioned() {
        let mut base = baseline(&[cyclomatic("f", 12.0)]);
        base.metrics.insert("ER-02".to_owned(), 0);
        let result = compare(
            &base,
            &[cyclomatic("f", 12.0)],
            &versions(),
            |_| true,
            &BTreeSet::new(),
        );
        assert!(result.version_changes.is_empty());
    }
}
