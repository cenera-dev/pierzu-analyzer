//! What metrics report: findings and their severity.

use crate::fingerprint::{Occurrence, fingerprint};
use crate::{Metric, RepoPath};

/// Reported for code the parser could not read as it is written.
pub const PARSE_ERROR: &str = "unreadable_code";

/// How serious a finding is. Ordered: `Info < Warning < Error`, so `severity >= Severity::Warning` works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl Severity {
    pub const ALL: [Self; 3] = [Self::Info, Self::Warning, Self::Error];

    /// The stable name output and `expected.json` use.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }

    /// The severity whose [`as_str`](Self::as_str) is `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|severity| severity.as_str() == name)
    }
}

/// Where a finding is: the unit it belongs to and the line to point the reader at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// Qualified unit name (e.g. `crate::run`).
    pub unit: String,
    /// Relative to the repository root.
    pub file: RepoPath,
    /// 1-based. Shown to the reader only; not part of the fingerprint.
    pub line: usize,
}

/// One result of a metric on a unit.
///
/// The fields are private and set only by [`Finding::measured`] and [`Finding::presence`], so the fingerprint
/// is always computed, and always matches the metric, file and unit it was computed from.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    metric: &'static str,
    metric_version: u32,
    location: Location,
    value: f64,
    threshold: Option<f64>,
    severity: Severity,
    message: String,
    discriminator: String,
    fingerprint: String,
    hint: &'static str,
}

/// What two findings of one metric on one unit have to do with each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FindingKind {
    Value,
    /// The discriminator is the match.
    Presence,
    /// The discriminator is the group, the value its size.
    CloneGroup,
    /// Compared by the lines of the file.
    UnreadableCode,
}

/// What every finding says: which metric reports it, where, how serious it is and why.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingBasics {
    pub metric: &'static str,
    pub metric_version: u32,
    pub location: Location,
    pub severity: Severity,
    pub message: String,
}

impl FindingBasics {
    /// What `metric` reports at `location`.
    pub fn of(
        metric: &dyn Metric,
        location: Location,
        severity: Severity,
        message: String,
    ) -> Self {
        Self {
            metric: metric.id(),
            metric_version: metric.version(),
            location,
            severity,
            message,
        }
    }
}

impl Finding {
    /// A value metric's finding: `value` was measured on the unit, `threshold` is the limit it crossed.
    ///
    /// `discriminator` tells apart several findings of one metric in one unit. Most value metrics have at
    /// most one finding per unit and pass `""`; clone metrics pass the clone group's hash.
    pub fn measured(
        basics: FindingBasics,
        discriminator: &str,
        value: f64,
        threshold: Option<f64>,
    ) -> Self {
        let FindingBasics {
            metric,
            metric_version,
            location,
            severity,
            message,
        } = basics;
        debug_assert!(location.line >= 1, "finding lines are 1-based");
        let fingerprint = fingerprint(metric, &location.file, &location.unit, discriminator);
        Self {
            metric,
            metric_version,
            location,
            value,
            threshold,
            severity,
            message,
            discriminator: discriminator.to_owned(),
            fingerprint,
            hint: "",
        }
    }

    /// A presence rule's finding (value `1.0`, no threshold). `occurrence` tells it apart from other matches
    /// in the same unit; get it from [`Occurrence::number`].
    pub fn presence(basics: FindingBasics, occurrence: &Occurrence) -> Self {
        Self::measured(basics, occurrence.key(), 1.0, None)
    }

    pub fn with_hint(self, hint: &'static str) -> Self {
        Self { hint, ..self }
    }

    pub fn hint(&self) -> Option<&'static str> {
        Some(self.hint).filter(|hint| !hint.is_empty())
    }

    /// The [`Metric::id`], e.g. `"cyclomatic_complexity"`.
    pub fn metric(&self) -> &'static str {
        self.metric
    }

    pub fn metric_version(&self) -> u32 {
        self.metric_version
    }

    /// Qualified unit name.
    pub fn unit(&self) -> &str {
        &self.location.unit
    }

    /// Relative to the repository root, with `/` separators on every OS.
    pub fn file(&self) -> &RepoPath {
        &self.location.file
    }

    /// 1-based line to point the reader at.
    pub fn line(&self) -> usize {
        self.location.line
    }

    /// Measured value; `1.0` for presence rules.
    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn threshold(&self) -> Option<f64> {
        self.threshold
    }

    pub fn severity(&self) -> Severity {
        self.severity
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// Tells apart the findings of one metric on one unit; empty when there is at most one.
    pub(crate) fn discriminator(&self) -> &str {
        &self.discriminator
    }

    pub(crate) fn kind(&self) -> FindingKind {
        if self.metric == PARSE_ERROR {
            return FindingKind::UnreadableCode;
        }
        match (self.discriminator.as_str(), self.threshold) {
            ("", _) => FindingKind::Value,
            (_, None) => FindingKind::Presence,
            (_, Some(_)) => FindingKind::CloneGroup,
        }
    }

    /// The hash of the group that a clone metric reports: each copy in one unit has a number after it.
    pub(crate) fn clone_group(&self) -> Option<&str> {
        let group = match self.discriminator.split_once('#') {
            Some((hash, _)) => hash,
            None => &self.discriminator,
        };
        (self.kind() == FindingKind::CloneGroup).then_some(group)
    }

    /// Hex SHA-1 identity (see [`fingerprint()`]).
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(file: &str, line: usize) -> Location {
        Location {
            unit: "crate::run".to_owned(),
            file: RepoPath::new(file).unwrap(),
            line,
        }
    }

    fn complexity_finding(location: Location) -> Finding {
        Finding::measured(
            FindingBasics {
                metric: "cyclomatic_complexity",
                metric_version: 1,
                location,
                severity: Severity::Warning,
                message: "complex".to_owned(),
            },
            "",
            12.0,
            Some(10.0),
        )
    }

    #[test]
    fn severities_have_stable_capitalised_names() {
        let names = Severity::ALL.map(Severity::as_str);
        assert_eq!(names, ["Info", "Warning", "Error"]);
        for severity in Severity::ALL {
            assert_eq!(Severity::from_name(severity.as_str()), Some(severity));
        }
        assert_eq!(Severity::from_name("warning"), None);
    }

    #[test]
    fn severity_is_ordered() {
        assert!(Severity::Info < Severity::Warning);
        assert!(Severity::Warning < Severity::Error);
        let mut all = [Severity::Error, Severity::Info, Severity::Warning];
        all.sort();
        assert_eq!(all, [Severity::Info, Severity::Warning, Severity::Error]);
    }

    #[test]
    fn value_finding_keeps_its_fields_and_fingerprint() {
        let finding = complexity_finding(at("src/a.rs", 7));
        assert_eq!(finding.metric(), "cyclomatic_complexity");
        assert_eq!(finding.metric_version(), 1);
        assert_eq!(finding.unit(), "crate::run");
        assert_eq!(finding.file().as_str(), "src/a.rs");
        assert_eq!(finding.line(), 7);
        assert_eq!(finding.value(), 12.0);
        assert_eq!(finding.kind(), FindingKind::Value);
        assert_eq!(finding.threshold(), Some(10.0));
        assert_eq!(finding.severity(), Severity::Warning);
        assert_eq!(finding.message(), "complex");
        // printf 'cyclomatic_complexity\0src/a.rs\0crate::run\0' | sha1sum
        assert_eq!(
            finding.fingerprint(),
            "5ca4ba83f66dfadcf3e1c9be10d596342e5433ca"
        );
    }

    #[test]
    fn line_is_not_part_of_the_fingerprint() {
        assert_eq!(
            complexity_finding(at("src/a.rs", 7)).fingerprint(),
            complexity_finding(at("src/a.rs", 300)).fingerprint()
        );
    }

    #[test]
    fn value_findings_differ_by_discriminator() {
        let group = |hash| {
            Finding::measured(
                FindingBasics {
                    metric: "exact_clones",
                    metric_version: 1,
                    location: at("src/a.rs", 3),
                    severity: Severity::Warning,
                    message: "clone".to_owned(),
                },
                hash,
                2.0,
                Some(2.0),
            )
        };
        assert_ne!(group("aa11").fingerprint(), group("bb22").fingerprint());
        assert_eq!(group("aa11").kind(), FindingKind::CloneGroup);
        assert_eq!(group("aa11").clone_group(), Some("aa11"));
        assert_eq!(group("aa11#1").clone_group(), Some("aa11"));
        assert_eq!(complexity_finding(at("src/a.rs", 7)).clone_group(), None);
    }

    #[test]
    fn presence_findings_differ_by_occurrence() {
        let numbered = Occurrence::number(["x.unwrap()", "x.unwrap()"]);
        let presence = |o| {
            Finding::presence(
                FindingBasics {
                    metric: "panicking_shortcuts",
                    metric_version: 1,
                    location: at("src/a.rs", 3),
                    severity: Severity::Error,
                    message: "unwrap".to_owned(),
                },
                o,
            )
        };
        let (first, second) = (presence(&numbered[0]), presence(&numbered[1]));
        assert_eq!(first.value(), 1.0);
        assert_eq!(first.kind(), FindingKind::Presence);
        assert_eq!(first.threshold(), None);
        assert_ne!(first.fingerprint(), second.fingerprint());
        // printf 'panicking_shortcuts\0src/a.rs\0crate::run\0x.unwrap()#1' | sha1sum
        assert_eq!(
            second.fingerprint(),
            "b15dccd6d8c036d0beb9789b9189c3ddeec397fd"
        );
    }
}
