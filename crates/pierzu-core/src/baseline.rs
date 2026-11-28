//! The baseline: the findings a repository has accepted, stored in `.pierzu/baseline.json` so the ratchet can
//! tell new findings from old ones.

use crate::{Finding, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

/// Where the baseline lives, relative to the repository root.
pub const BASELINE_PATH: &str = ".pierzu/baseline.json";
const BASELINE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    pub version: u32,
    pub tool_version: String,
    /// The commit checked out when it was written; `None` outside a git repository.
    pub commit: Option<String>,
    /// Every metric's version when it was written, so the ratchet can tell which counting rules changed since.
    pub metrics: BTreeMap<String, u32>,
    /// Sorted by file, metric, unit and fingerprint, so rewriting it changes only the lines that changed.
    pub entries: Vec<BaselineEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaselineEntry {
    pub fingerprint: String,
    pub metric: String,
    /// Relative to the repository root, as findings write it.
    pub file: String,
    pub unit: String,
    pub value: f64,
}

/// How a baseline differs from an older one: entries added and removed (by fingerprint), and entries whose value
/// went up (a change accepting its own regression).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BaselineEdit {
    pub added: usize,
    pub removed: usize,
    pub raised: usize,
}

impl fmt::Display for BaselineEdit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let plural = |count: usize, one: &'static str, many: &'static str| {
            if count == 1 { one } else { many }
        };
        write!(
            f,
            "+{} {}, -{} {}, {} {} raised",
            self.added,
            plural(self.added, "entry", "entries"),
            self.removed,
            plural(self.removed, "entry", "entries"),
            self.raised,
            plural(self.raised, "value", "values"),
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum BaselineError {
    #[error("not a baseline file: {0}")]
    Malformed(serde_json::Error),
    #[error(
        "baseline format version {0} is not supported (this Pierzu reads version {BASELINE_VERSION})"
    )]
    UnsupportedVersion(u32),
}

impl Baseline {
    /// The baseline of `findings`: one entry per finding at Warning or above. `metrics` holds the version of
    /// every metric Pierzu has.
    pub fn new<'a>(
        findings: impl IntoIterator<Item = &'a Finding>,
        metrics: BTreeMap<String, u32>,
        tool_version: &str,
        commit: Option<String>,
    ) -> Self {
        let entries = accepted(findings).map(BaselineEntry::from).collect();
        let mut baseline = Self {
            version: BASELINE_VERSION,
            tool_version: tool_version.to_owned(),
            commit,
            metrics,
            entries,
        };
        baseline.sort_entries();
        baseline
    }

    /// Adds the entries of `older` that `keep` accepts: accepted findings this baseline's run could not see
    /// (outside the analyzed folder, say).
    ///
    /// Errors, changing nothing, with the ID of a kept entry's metric whose version differs between the two:
    /// this baseline's version map would claim its kept values were measured by the new counting rules.
    pub fn keep_entries_of(
        &mut self,
        older: &Baseline,
        keep: impl Fn(&BaselineEntry) -> bool,
    ) -> Result<(), String> {
        let kept: Vec<&BaselineEntry> = older.entries.iter().filter(|entry| keep(entry)).collect();
        let changed = older.changed_metrics(&self.metrics);
        if let Some(entry) = kept
            .iter()
            .find(|entry| changed.contains(&entry.metric.as_str()))
        {
            return Err(entry.metric.clone());
        }
        self.entries.extend(kept.into_iter().cloned());
        self.sort_entries();
        Ok(())
    }

    /// Removes the entries `observed` accepts (the run could have found them) that no finding at Warning or
    /// above matches any more: what was fixed. Never adds an entry or changes a value. Returns how many it
    /// removed.
    pub fn prune<'a>(
        &mut self,
        findings: impl IntoIterator<Item = &'a Finding>,
        observed: impl Fn(&BaselineEntry) -> bool,
    ) -> usize {
        let fixed: HashSet<String> = self
            .fixed(findings, observed)
            .into_iter()
            .map(|entry| entry.fingerprint.clone())
            .collect();
        self.entries
            .retain(|entry| !fixed.contains(&entry.fingerprint));
        fixed.len()
    }

    /// The entries `observed` accepts that no finding at Warning or above matches any more.
    pub fn fixed<'a>(
        &self,
        findings: impl IntoIterator<Item = &'a Finding>,
        observed: impl Fn(&BaselineEntry) -> bool,
    ) -> Vec<&BaselineEntry> {
        let current: HashSet<&str> = accepted(findings).map(Finding::fingerprint).collect();
        self.entries
            .iter()
            .filter(|entry| observed(entry) && !current.contains(entry.fingerprint.as_str()))
            .collect()
    }

    /// What changed since `older` (`None`: there was no baseline): entries added or removed, and values that went
    /// up. `None` when there is nothing of those. A metric whose rules changed counts differently, so its raised
    /// values don't show the code getting worse and are left out.
    pub fn edit_since(&self, older: Option<&Baseline>) -> Option<BaselineEdit> {
        let before = older.map(Baseline::by_fingerprint).unwrap_or_default();
        let now = self.by_fingerprint();
        let recounted = older
            .map(|older| older.changed_metrics(&self.metrics))
            .unwrap_or_default();
        let raised = |(fingerprint, entry): (&&str, &&BaselineEntry)| {
            before
                .get(fingerprint)
                .is_some_and(|was| entry.value > was.value)
                && !recounted.contains(&entry.metric.as_str())
        };
        let edit = BaselineEdit {
            added: now.keys().filter(|key| !before.contains_key(*key)).count(),
            removed: before.keys().filter(|key| !now.contains_key(*key)).count(),
            raised: now.iter().filter(|entry| raised(*entry)).count(),
        };
        (edit.added + edit.removed + edit.raised > 0).then_some(edit)
    }

    fn by_fingerprint(&self) -> HashMap<&str, &BaselineEntry> {
        self.entries
            .iter()
            .map(|entry| (entry.fingerprint.as_str(), entry))
            .collect()
    }

    /// The metrics whose version in this baseline is not the one in `current`, or that it doesn't list.
    pub fn changed_metrics<'a>(&self, current: &'a BTreeMap<String, u32>) -> Vec<&'a str> {
        current
            .iter()
            .filter(|(id, version)| self.metrics.get(*id) != Some(version))
            .map(|(id, _)| id.as_str())
            .collect()
    }

    /// Sorted, without repeated fingerprints (the first stays). A fingerprint hashes the file, metric and unit,
    /// so equal ones end up next to each other.
    fn sort_entries(&mut self) {
        self.entries.sort_by(|a, b| entry_key(a).cmp(&entry_key(b)));
        self.entries.dedup_by(|a, b| a.fingerprint == b.fingerprint);
    }

    /// Pretty-printed and ending in a newline, so the file diffs well in review. JSON has no infinity or NaN,
    /// so an entry with such a value is an error rather than a file that can't be read back.
    pub fn to_json(&self) -> serde_json::Result<String> {
        if let Some(entry) = self.entries.iter().find(|entry| !entry.value.is_finite()) {
            return Err(serde::ser::Error::custom(format!(
                "{} {} in {} has no finite value",
                entry.metric, entry.unit, entry.file
            )));
        }
        let mut text = serde_json::to_string_pretty(self)?;
        text.push('\n');
        Ok(text)
    }

    pub fn from_json(text: &str) -> Result<Self, BaselineError> {
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        let Version { version } = serde_json::from_str(text).map_err(BaselineError::Malformed)?;
        if version != BASELINE_VERSION {
            return Err(BaselineError::UnsupportedVersion(version));
        }
        serde_json::from_str(text).map_err(BaselineError::Malformed)
    }
}

impl From<&Finding> for BaselineEntry {
    fn from(finding: &Finding) -> Self {
        Self {
            fingerprint: finding.fingerprint().to_owned(),
            metric: finding.metric().to_owned(),
            file: finding.file().as_str().to_owned(),
            unit: finding.unit().to_owned(),
            value: finding.value(),
        }
    }
}

/// The findings a baseline holds: Warning and above.
pub(crate) fn accepted<'a>(
    findings: impl IntoIterator<Item = &'a Finding>,
) -> impl Iterator<Item = &'a Finding> {
    findings
        .into_iter()
        .filter(|finding| finding.severity() >= Severity::Warning)
}

fn entry_key(entry: &BaselineEntry) -> (&str, &str, &str, &str) {
    (&entry.file, &entry.metric, &entry.unit, &entry.fingerprint)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FindingBasics, Location, RepoPath};

    fn finding(metric: &'static str, file: &str, unit: &str, severity: Severity) -> Finding {
        let location = Location {
            unit: unit.to_owned(),
            file: RepoPath::new(file).unwrap(),
            line: 3,
        };
        Finding::measured(
            FindingBasics {
                metric,
                metric_version: 1,
                location,
                severity,
                message: String::new(),
            },
            "",
            12.0,
            Some(10.0),
        )
    }

    fn versions() -> BTreeMap<String, u32> {
        BTreeMap::from([("CX-01".to_owned(), 1), ("ER-02".to_owned(), 2)])
    }

    fn baseline(findings: &[Finding]) -> Baseline {
        Baseline::new(findings, versions(), "0.1.0", Some("abc123".to_owned()))
    }

    fn units(baseline: &Baseline) -> Vec<(&str, &str)> {
        baseline
            .entries
            .iter()
            .map(|entry| (entry.file.as_str(), entry.unit.as_str()))
            .collect()
    }

    #[test]
    fn keeps_warnings_and_errors_sorted_by_file() {
        let findings = [
            finding("CX-01", "src/b.rs", "b::f", Severity::Error),
            finding("CX-01", "src/a.rs", "a::g", Severity::Info),
            finding("CX-01", "src/a.rs", "a::f", Severity::Warning),
        ];
        let baseline = baseline(&findings);
        assert_eq!(
            units(&baseline),
            [("src/a.rs", "a::f"), ("src/b.rs", "b::f")]
        );
        assert_eq!(baseline.entries[0].fingerprint, findings[2].fingerprint());
        assert_eq!(baseline.entries[0].value, 12.0);
    }

    #[test]
    fn json_round_trips_in_the_documented_shape() {
        let findings = [finding(
            "CX-01",
            "src/a.rs",
            "crate::run",
            Severity::Warning,
        )];
        let baseline = baseline(&findings);
        let json = baseline.to_json().unwrap();
        let fingerprint = findings[0].fingerprint();
        assert_eq!(
            json,
            format!(
                r#"{{
  "version": 1,
  "tool_version": "0.1.0",
  "commit": "abc123",
  "metrics": {{
    "CX-01": 1,
    "ER-02": 2
  }},
  "entries": [
    {{
      "fingerprint": "{fingerprint}",
      "metric": "CX-01",
      "file": "src/a.rs",
      "unit": "crate::run",
      "value": 12.0
    }}
  ]
}}
"#
            )
        );
        assert_eq!(Baseline::from_json(&json).unwrap(), baseline);
    }

    #[test]
    fn rejects_other_versions_and_other_files() {
        let future = r#"{"version": 2, "entries": "a new shape"}"#;
        assert!(matches!(
            Baseline::from_json(future),
            Err(BaselineError::UnsupportedVersion(2))
        ));
        assert!(matches!(
            Baseline::from_json("[1, 2]"),
            Err(BaselineError::Malformed(_))
        ));
        assert!(matches!(
            Baseline::from_json(r#"{"version": 1}"#),
            Err(BaselineError::Malformed(_))
        ));
    }

    #[test]
    fn keeps_the_entries_of_files_outside_the_analyzed_folder() {
        let older = baseline(&[
            finding("CX-01", "lib/b.rs", "b::f", Severity::Warning),
            finding("CX-01", "src/a.rs", "a::old", Severity::Warning),
        ]);
        let mut newer = baseline(&[finding("CX-01", "src/a.rs", "a::new", Severity::Warning)]);
        newer
            .keep_entries_of(&older, |entry| !entry.file.starts_with("src/"))
            .unwrap();
        assert_eq!(
            units(&newer),
            [("lib/b.rs", "b::f"), ("src/a.rs", "a::new")]
        );
    }

    #[test]
    fn keeping_entries_measured_by_another_metric_version_is_refused() {
        let older = baseline(&[finding("CX-01", "lib/b.rs", "b::f", Severity::Warning)]);
        let mut newer = baseline(&[]);
        newer.metrics.insert("CX-01".to_owned(), 2);
        assert_eq!(
            newer.keep_entries_of(&older, |_| true),
            Err("CX-01".to_owned())
        );
        assert!(newer.entries.is_empty());
        newer.metrics.insert("CX-01".to_owned(), 1);
        newer.metrics.insert("ER-02".to_owned(), 9);
        assert_eq!(newer.keep_entries_of(&older, |_| true), Ok(()));
    }

    #[test]
    fn a_value_json_cannot_hold_is_an_error() {
        let mut baseline = baseline(&[finding("CX-01", "src/a.rs", "a::f", Severity::Warning)]);
        baseline.entries[0].value = f64::INFINITY;
        let error = baseline.to_json().unwrap_err().to_string();
        assert!(
            error.contains("CX-01 a::f in src/a.rs has no finite value"),
            "{error}"
        );
    }

    #[test]
    fn counts_the_entries_added_and_removed_since_an_older_baseline() {
        let older = baseline(&[
            finding("CX-01", "src/a.rs", "a::kept", Severity::Warning),
            finding("CX-01", "src/a.rs", "a::gone", Severity::Warning),
        ]);
        let newer = baseline(&[
            finding("CX-01", "src/a.rs", "a::kept", Severity::Warning),
            finding("CX-01", "src/a.rs", "a::new", Severity::Warning),
            finding("CX-01", "src/b.rs", "b::new", Severity::Warning),
        ]);
        assert_eq!(
            newer.edit_since(Some(&older)),
            Some(BaselineEdit {
                added: 2,
                removed: 1,
                raised: 0
            })
        );
        assert_eq!(older.edit_since(Some(&older)), None);
        assert_eq!(
            older.edit_since(None),
            Some(BaselineEdit {
                added: 2,
                removed: 0,
                raised: 0
            })
        );
    }

    #[test]
    fn a_raised_value_is_an_edit() {
        let older = baseline(&[finding("CX-01", "src/a.rs", "a::f", Severity::Warning)]);
        let mut newer = older.clone();
        newer.entries[0].value = 15.0;
        let edit = newer.edit_since(Some(&older)).unwrap();
        assert_eq!(edit.to_string(), "+0 entries, -0 entries, 1 value raised");
        newer.entries[0].value = 3.0;
        assert_eq!(newer.edit_since(Some(&older)), None);
        newer.entries[0].value = 15.0;
        newer.metrics.insert("CX-01".to_owned(), 2);
        assert_eq!(
            newer.edit_since(Some(&older)),
            None,
            "the new rules count more; nothing got worse"
        );
    }

    #[test]
    fn prune_removes_an_entry_whose_finding_fell_to_info() {
        let mut baseline = baseline(&[finding("CX-01", "src/a.rs", "a::f", Severity::Warning)]);
        let now = [finding("CX-01", "src/a.rs", "a::f", Severity::Info)];
        assert_eq!(baseline.prune(&now, |_| true), 1);
    }

    #[test]
    fn prune_removes_only_fixed_entries_in_scope() {
        let old = [
            finding("CX-01", "src/a.rs", "a::fixed", Severity::Warning),
            finding("CX-01", "src/a.rs", "a::kept", Severity::Warning),
            finding("CX-01", "lib/b.rs", "b::elsewhere", Severity::Warning),
        ];
        let mut baseline = baseline(&old);
        let now = [
            finding("CX-01", "src/a.rs", "a::kept", Severity::Error),
            finding("CX-01", "src/a.rs", "a::new", Severity::Warning),
        ];
        let removed = baseline.prune(&now, |entry| entry.file.starts_with("src/"));
        assert_eq!(removed, 1);
        assert_eq!(
            units(&baseline),
            [("lib/b.rs", "b::elsewhere"), ("src/a.rs", "a::kept")]
        );
        assert_eq!(baseline.commit.as_deref(), Some("abc123"));
    }
}
