//! The ratchet: comparing findings with a baseline, so a change may keep or reduce old problems but not add new
//! ones or make old ones worse.

use crate::baseline::accepted;
use crate::{Baseline, BaselineEntry, Finding};
use std::collections::{BTreeMap, HashMap, HashSet};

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

/// What findings are compared with.
pub struct Ratchet<'a> {
    pub baseline: &'a Baseline,
    /// The current version of every metric.
    pub versions: &'a BTreeMap<String, u32>,
    /// Which entries the run could have found again: only those can be fixed.
    pub observed: &'a dyn Fn(&BaselineEntry) -> bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChangeKind {
    New,
    Worse,
    Improved,
}

impl Ratchet<'_> {
    /// Compares `findings` (in the engine's order) with the baseline.
    pub fn compare(&self, findings: &[Finding]) -> Comparison {
        let changed: HashSet<&str> = self
            .baseline
            .changed_metrics(self.versions)
            .into_iter()
            .collect();
        let mut comparison = self.changes(findings, &changed);
        comparison.fixed = self
            .baseline
            .fixed(findings, self.observed)
            .into_iter()
            .cloned()
            .collect();
        comparison.version_changes = self.version_changes(&comparison, &changed);
        comparison
    }

    fn changes(&self, findings: &[Finding], changed_metrics: &HashSet<&str>) -> Comparison {
        let entries: HashMap<&str, &BaselineEntry> = self
            .baseline
            .entries
            .iter()
            .map(|entry| (entry.fingerprint.as_str(), entry))
            .collect();
        let mut comparison = Comparison::default();
        for finding in accepted(findings) {
            let entry = entries.get(finding.fingerprint()).copied();
            let Some(kind) = change_kind(finding, entry) else {
                continue;
            };
            let fails = kind != ChangeKind::Improved && !changed_metrics.contains(finding.metric());
            let change = Change::of(finding, entry, fails);
            match kind {
                ChangeKind::New => comparison.new.push(change),
                ChangeKind::Worse => comparison.worse.push(change),
                ChangeKind::Improved => comparison.improved.push(change),
            }
        }
        comparison
    }

    /// The changed metrics this comparison holds a change or an observed entry of.
    fn version_changes(
        &self,
        comparison: &Comparison,
        changed_metrics: &HashSet<&str>,
    ) -> Vec<MetricVersionChange> {
        let observed = self
            .baseline
            .entries
            .iter()
            .filter(|entry| (self.observed)(entry))
            .map(|entry| entry.metric.as_str());
        let compared: HashSet<&str> = comparison
            .new
            .iter()
            .chain(&comparison.worse)
            .chain(&comparison.improved)
            .map(|change| change.metric)
            .chain(observed)
            .collect();
        self.versions
            .iter()
            .filter(|(id, _)| {
                changed_metrics.contains(id.as_str()) && compared.contains(id.as_str())
            })
            .map(|(id, &version)| MetricVersionChange {
                metric: id.clone(),
                baseline_version: self.baseline.metrics.get(id).copied(),
                version,
            })
            .collect()
    }
}

/// `None` when the baseline holds the finding with the same value.
fn change_kind(finding: &Finding, entry: Option<&BaselineEntry>) -> Option<ChangeKind> {
    match entry {
        None => Some(ChangeKind::New),
        Some(entry) if finding.value() > entry.value => Some(ChangeKind::Worse),
        Some(entry) if finding.value() < entry.value => Some(ChangeKind::Improved),
        Some(_) => None,
    }
}

impl Change {
    fn of(finding: &Finding, entry: Option<&BaselineEntry>, fails: bool) -> Self {
        Self {
            fingerprint: finding.fingerprint().to_owned(),
            metric: finding.metric(),
            file: finding.file().as_str().to_owned(),
            line: finding.line(),
            unit: finding.unit().to_owned(),
            value: finding.value(),
            baseline_value: entry.map(|entry| entry.value),
            fails,
        }
    }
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
            metric: "cyclomatic_complexity",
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
                    metric: "panicking_shortcuts",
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
        BTreeMap::from([
            ("cyclomatic_complexity".to_owned(), 1),
            ("panicking_shortcuts".to_owned(), 1),
        ])
    }

    fn baseline(findings: &[Finding]) -> Baseline {
        Baseline::new(findings, versions(), "0.1.0", None)
    }

    fn compare(
        baseline: &Baseline,
        findings: &[Finding],
        observed: impl Fn(&BaselineEntry) -> bool,
    ) -> Comparison {
        let ratchet = Ratchet {
            baseline,
            versions: &versions(),
            observed: &observed,
        };
        ratchet.compare(findings)
    }

    fn compared(base: &[Finding], head: &[Finding]) -> Comparison {
        compare(&baseline(base), head, |_| true)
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
        let result = compare(&base, &[], |_| false);
        assert!(result.fixed.is_empty());
    }

    #[test]
    fn a_changed_metric_is_compared_but_never_fails() {
        let mut base = baseline(&[cyclomatic("f", 12.0)]);
        base.metrics.insert("cyclomatic_complexity".to_owned(), 0);
        let head = [cyclomatic("f", 14.0), cyclomatic("g", 11.0)];
        let result = compare(&base, &head, |_| true);
        assert_eq!(result.worse.len(), 1);
        assert_eq!(result.new.len(), 1);
        assert!(result.passed());
        assert_eq!(
            result.version_changes,
            [MetricVersionChange {
                metric: "cyclomatic_complexity".to_owned(),
                baseline_version: Some(0),
                version: 1
            }]
        );
    }

    #[test]
    fn a_metric_the_baseline_does_not_know_never_fails() {
        let mut base = baseline(&[]);
        base.metrics.remove("panicking_shortcuts");
        let result = compare(&base, &unwraps("f", 1), |_| true);
        assert_eq!(result.new.len(), 1);
        assert!(result.passed());
        assert_eq!(result.version_changes[0].baseline_version, None);
    }

    #[test]
    fn unrelated_changed_metrics_are_not_mentioned() {
        let mut base = baseline(&[cyclomatic("f", 12.0)]);
        base.metrics.insert("panicking_shortcuts".to_owned(), 0);
        let result = compare(&base, &[cyclomatic("f", 12.0)], |_| true);
        assert!(result.version_changes.is_empty());
    }
}
