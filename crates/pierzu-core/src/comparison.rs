//! What a change makes new or worse, from the analysis of the code before it (the base) and after it.

mod became_test_code;
mod block_counts;
mod clone_groups;
mod file_pairs;
mod needs_human;
mod new_functions;
mod production_code;
mod similarity;
mod unit_pairs;
mod unit_text;
mod weakened_tests;

pub use became_test_code::{MadeTestCode, became_test_code};
pub use block_counts::BlockCounts;
pub use needs_human::{Mark, MarkKind, needs_human};
pub use new_functions::new_functions;
pub use production_code::{CodeWords, production_code_words};
pub use similarity::shared_parts;
pub use weakened_tests::{
    Assertion, FileTests, TestAssertions, WeakenedTest, Weakening, weakened_tests,
};

use crate::engine::sort_key;
use crate::finding::FindingKind;
use crate::{AnalyzedFile, Finding, Occurrence, Severity};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use unit_pairs::{Followed, Origin, UnitId, UnitPairs};

/// One side of a comparison. `files` are sorted by path, as loaded; `findings` are those left after suppressing.
#[derive(Debug, Clone, Copy)]
pub struct ComparedCode<'a> {
    pub files: &'a [AnalyzedFile],
    pub findings: &'a [Finding],
    /// Of the same files, or else new clones pass.
    pub blocks: &'a BlockCounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    New,
    Worse,
}

/// A finding of the change that the base does not have, or has with a lower value.
#[derive(Debug, Clone, PartialEq)]
pub struct Regression<'a> {
    finding: &'a Finding,
    status: Status,
    base_value: Option<f64>,
    hides_production_code: bool,
}

impl<'a> Regression<'a> {
    fn new(finding: &'a Finding) -> Self {
        Self {
            finding,
            status: Status::New,
            base_value: None,
            hides_production_code: false,
        }
    }

    fn worse(finding: &'a Finding, base_value: impl Into<Option<f64>>) -> Self {
        Self {
            finding,
            status: Status::Worse,
            base_value: base_value.into(),
            hides_production_code: false,
        }
    }

    pub fn finding(&self) -> &'a Finding {
        self.finding
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// `None` when it is new, and for unreadable code, which is compared by lines and has no value.
    pub fn base_value(&self) -> Option<f64> {
        self.base_value
    }

    /// More code that could not be read fails too, because it hides findings; except in a test file, where most metrics
    /// measure nothing.
    pub fn fails(&self) -> bool {
        self.finding.severity() >= Severity::Warning || self.hides_production_code
    }
}

/// The regressions of `change`, in the engine's order.
pub fn compare<'a>(base: &ComparedCode, change: &ComparedCode<'a>) -> Vec<Regression<'a>> {
    compare_shown(base, change, |_| true)
}

/// Like [`compare`], but only those on findings that `is_shown` accepts. A clone group is there when a member that the
/// change wrote is.
pub fn compare_shown<'a>(
    base: &ComparedCode,
    change: &ComparedCode<'a>,
    is_shown: impl Fn(&Finding) -> bool,
) -> Vec<Regression<'a>> {
    let files = file_pairs::pair(base.files, change.files);
    let followed = Followed::WithFindings(change.findings);
    let units = UnitPairs::new(base.files, change.files, &files, followed);
    let before = FindingsByUnit::new(base, |finding| {
        units
            .base_unit(finding)
            .filter(|_| !units.is_in_kept_function(finding))
    });
    let after = FindingsByUnit::new(change, |finding| {
        units
            .change_unit(finding)
            .filter(|_| !units.is_in_old_function(finding))
    });

    let mut regressions = unreadable_code(base, change, &files);
    for (&(unit, metric), found) in &after.of_units {
        let known = match units.origin(unit) {
            Origin::SameText(_) => continue,
            Origin::Changed(origin) => before.of(origin, metric),
            Origin::None => &[],
        };
        regressions.extend(increases(found, known));
    }
    regressions.retain(|regression| is_shown(regression.finding));
    regressions.extend(clone_groups::regressions(base, change, &units, &is_shown));
    regressions.sort_by(|a, b| sort_key(a.finding).cmp(&sort_key(b.finding)));
    regressions
}

/// The findings of one metric on one unit, without clones and unreadable code.
struct FindingsByUnit<'a> {
    of_units: HashMap<(UnitId, &'static str), Vec<&'a Finding>>,
}

impl<'a> FindingsByUnit<'a> {
    /// `unit_of` gives no unit for a finding that is not compared.
    fn new(code: &ComparedCode<'a>, unit_of: impl Fn(&Finding) -> Option<UnitId>) -> Self {
        let mut of_units: HashMap<_, Vec<_>> = HashMap::new();
        for finding in code.findings {
            let is_compared_by_unit =
                matches!(finding.kind(), FindingKind::Value | FindingKind::Presence);
            if is_compared_by_unit && let Some(unit) = unit_of(finding) {
                let key = (unit, finding.metric());
                of_units.entry(key).or_default().push(finding);
            }
        }
        Self { of_units }
    }

    fn of(&self, unit: UnitId, metric: &'static str) -> &[&'a Finding] {
        self.of_units
            .get(&(unit, metric))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

fn increases<'a>(after: &[&'a Finding], before: &[&Finding]) -> Vec<Regression<'a>> {
    let is_presence = after
        .first()
        .is_some_and(|finding| finding.kind() == FindingKind::Presence);
    if is_presence {
        return new_matches(after, before);
    }
    if before.is_empty() {
        return after
            .iter()
            .map(|finding| Regression::new(finding))
            .collect();
    }
    let base_value = before
        .iter()
        .map(|finding| finding.value())
        .fold(0.0, f64::max);
    after
        .iter()
        .filter(|finding| finding.value() > base_value)
        .map(|finding| Regression::worse(finding, base_value))
        .collect()
}

/// The matches above the number that the base has, of any severity and of each one: first those whose text the base does
/// not have, the most serious first.
fn new_matches<'a>(after: &[&'a Finding], before: &[&Finding]) -> Vec<Regression<'a>> {
    let mut known: HashMap<&str, usize> = HashMap::new();
    for finding in before {
        *known
            .entry(Occurrence::text_of(finding.discriminator()))
            .or_default() += 1;
    }
    let mut ranked: Vec<(bool, Reverse<Severity>, &Finding)> = Vec::new();
    for finding in after {
        let left = known
            .get_mut(Occurrence::text_of(finding.discriminator()))
            .filter(|left| **left > 0);
        let is_known = left.map(|left| *left -= 1).is_some();
        ranked.push((is_known, Reverse(finding.severity()), finding));
    }
    ranked.sort_by_key(|&(is_known, severity, _)| (is_known, severity));
    let ranked: Vec<&Finding> = ranked.into_iter().map(|(_, _, finding)| finding).collect();
    let mut reported: Vec<&Finding> = Vec::new();
    for severity in Severity::ALL.into_iter().rev() {
        let count = |findings: &[&Finding]| {
            let serious = findings.iter().filter(|one| one.severity() >= severity);
            serious.count()
        };
        let surplus = count(after).saturating_sub(count(before));
        let missing = surplus.saturating_sub(count(&reported));
        let more: Vec<&Finding> = ranked
            .iter()
            .copied()
            .filter(|finding| finding.severity() >= severity)
            .filter(|finding| !reported.iter().any(|one| std::ptr::eq(*one, *finding)))
            .take(missing)
            .collect();
        reported.extend(more);
    }
    reported.into_iter().map(Regression::new).collect()
}

/// At most one per file: the first finding that the base does not have, or the first one.
fn unreadable_code<'a>(
    base: &ComparedCode,
    change: &ComparedCode<'a>,
    files: &[Option<usize>],
) -> Vec<Regression<'a>> {
    let mut by_file: HashMap<usize, Vec<&Finding>> = HashMap::new();
    for finding in change.findings {
        if finding.kind() == FindingKind::UnreadableCode
            && let Some(file) = AnalyzedFile::position(change.files, finding.file())
        {
            by_file.entry(file).or_default().push(finding);
        }
    }
    let known: HashSet<&str> = base
        .findings
        .iter()
        .map(|finding| finding.fingerprint())
        .collect();
    by_file
        .into_iter()
        .filter_map(|(file, findings)| {
            let before = files[file].map(|origin| UnreadableLines::of(&base.files[origin]));
            let before = before.unwrap_or_default();
            let after = UnreadableLines::of(&change.files[file]);
            if after.all <= before.all && after.in_production <= before.in_production {
                return None;
            }
            let is_unknown = |finding: &&&Finding| !known.contains(finding.fingerprint());
            let finding = findings.iter().find(is_unknown).or(findings.first())?;
            let regression = match before.all {
                0 => Regression::new(finding),
                _ => Regression::worse(finding, None),
            };
            Some(Regression {
                hides_production_code: after.in_production > before.in_production,
                ..regression
            })
        })
        .collect()
}

#[derive(Default)]
struct UnreadableLines {
    all: usize,
    in_production: usize,
}

impl UnreadableLines {
    /// A test file by its path: the code cannot make it one, as a broken test module that stretches over the code after
    /// it would.
    fn of(file: &AnalyzedFile) -> Self {
        let all = file.parsed().unreadable_line_count();
        let in_production = if file.is_test_file() { 0 } else { all };
        Self { all, in_production }
    }
}
