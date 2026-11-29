//! The baseline: the findings a repository has accepted, stored in `.pierzu/baseline.json` so the ratchet can
//! tell new findings from old ones.

use crate::{Finding, Severity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Where the baseline lives, relative to the repository root.
pub const BASELINE_PATH: &str = ".pierzu/baseline.json";
const BASELINE_VERSION: u32 = 2;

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

#[derive(Debug, thiserror::Error)]
pub enum BaselineError {
    #[error("not a baseline file: {0}")]
    Malformed(serde_json::Error),
    #[error(
        "baseline format version {0} is outdated (this Pierzu reads version {BASELINE_VERSION})"
    )]
    OutdatedVersion(u32),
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
    /// Errors, changing nothing, with the name of a kept entry's metric whose version differs between the two:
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
        if version < BASELINE_VERSION {
            return Err(BaselineError::OutdatedVersion(version));
        }
        if version > BASELINE_VERSION {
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
        BTreeMap::from([
            ("cyclomatic_complexity".to_owned(), 1),
            ("panicking_shortcuts".to_owned(), 2),
        ])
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
            finding("cyclomatic_complexity", "src/b.rs", "b::f", Severity::Error),
            finding("cyclomatic_complexity", "src/a.rs", "a::g", Severity::Info),
            finding(
                "cyclomatic_complexity",
                "src/a.rs",
                "a::f",
                Severity::Warning,
            ),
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
            "cyclomatic_complexity",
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
  "version": 2,
  "tool_version": "0.1.0",
  "commit": "abc123",
  "metrics": {{
    "cyclomatic_complexity": 1,
    "panicking_shortcuts": 2
  }},
  "entries": [
    {{
      "fingerprint": "{fingerprint}",
      "metric": "cyclomatic_complexity",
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
        assert!(matches!(
            Baseline::from_json(r#"{"version": 1, "entries": "an old shape"}"#),
            Err(BaselineError::OutdatedVersion(1))
        ));
        assert!(matches!(
            Baseline::from_json(r#"{"version": 3, "entries": "a new shape"}"#),
            Err(BaselineError::UnsupportedVersion(3))
        ));
        assert!(matches!(
            Baseline::from_json("[1, 2]"),
            Err(BaselineError::Malformed(_))
        ));
        assert!(matches!(
            Baseline::from_json(r#"{"version": 2}"#),
            Err(BaselineError::Malformed(_))
        ));
    }

    #[test]
    fn keeps_the_entries_of_files_outside_the_analyzed_folder() {
        let older = baseline(&[
            finding(
                "cyclomatic_complexity",
                "lib/b.rs",
                "b::f",
                Severity::Warning,
            ),
            finding(
                "cyclomatic_complexity",
                "src/a.rs",
                "a::old",
                Severity::Warning,
            ),
        ]);
        let mut newer = baseline(&[finding(
            "cyclomatic_complexity",
            "src/a.rs",
            "a::new",
            Severity::Warning,
        )]);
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
        let older = baseline(&[finding(
            "cyclomatic_complexity",
            "lib/b.rs",
            "b::f",
            Severity::Warning,
        )]);
        let mut newer = baseline(&[]);
        newer.metrics.insert("cyclomatic_complexity".to_owned(), 2);
        assert_eq!(
            newer.keep_entries_of(&older, |_| true),
            Err("cyclomatic_complexity".to_owned())
        );
        assert!(newer.entries.is_empty());
        newer.metrics.insert("cyclomatic_complexity".to_owned(), 1);
        newer.metrics.insert("panicking_shortcuts".to_owned(), 9);
        assert_eq!(newer.keep_entries_of(&older, |_| true), Ok(()));
    }

    #[test]
    fn a_value_json_cannot_hold_is_an_error() {
        let mut baseline = baseline(&[finding(
            "cyclomatic_complexity",
            "src/a.rs",
            "a::f",
            Severity::Warning,
        )]);
        baseline.entries[0].value = f64::INFINITY;
        let error = baseline.to_json().unwrap_err().to_string();
        assert!(
            error.contains("cyclomatic_complexity a::f in src/a.rs has no finite value"),
            "{error}"
        );
    }

    #[test]
    fn prune_removes_an_entry_whose_finding_fell_to_info() {
        let mut baseline = baseline(&[finding(
            "cyclomatic_complexity",
            "src/a.rs",
            "a::f",
            Severity::Warning,
        )]);
        let now = [finding(
            "cyclomatic_complexity",
            "src/a.rs",
            "a::f",
            Severity::Info,
        )];
        assert_eq!(baseline.prune(&now, |_| true), 1);
    }

    #[test]
    fn prune_removes_only_fixed_entries_in_scope() {
        let old = [
            finding(
                "cyclomatic_complexity",
                "src/a.rs",
                "a::fixed",
                Severity::Warning,
            ),
            finding(
                "cyclomatic_complexity",
                "src/a.rs",
                "a::kept",
                Severity::Warning,
            ),
            finding(
                "cyclomatic_complexity",
                "lib/b.rs",
                "b::elsewhere",
                Severity::Warning,
            ),
        ];
        let mut baseline = baseline(&old);
        let now = [
            finding(
                "cyclomatic_complexity",
                "src/a.rs",
                "a::kept",
                Severity::Error,
            ),
            finding(
                "cyclomatic_complexity",
                "src/a.rs",
                "a::new",
                Severity::Warning,
            ),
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
