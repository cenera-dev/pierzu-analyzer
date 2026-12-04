//! Recall, false findings and precision of each check, and its verdict against the target.

use super::cases::{CaseOutcome, Weight};
use super::real_findings::{Label, RealFinding};
use pierzu_core::Severity;
use std::collections::BTreeMap;

/// The user's target for every check: 90% of planted defects caught, 90% of real findings right.
pub const TARGET_PERCENT: usize = 90;
/// An Info check whose real findings are right less often than this is dropped.
pub const INFO_DROP_PERCENT: usize = 70;

const INFO: Weight = Weight::Finding(Severity::Info);

#[derive(Debug, Default)]
pub struct CheckScore {
    pub check: String,
    pub planted: usize,
    pub caught_by_check: usize,
    pub caught_by_others: usize,
    pub negative_cases: usize,
    pub negative_cases_fired: usize,
    /// Reports in the cases with a planted defect, beyond the planted places.
    pub extra_reports: usize,
    pub weight: Option<Weight>,
    pub real_right: usize,
    pub real_labelled: usize,
    pub real_unlabelled: usize,
}

impl CheckScore {
    pub fn caught(&self) -> usize {
        self.caught_by_check + self.caught_by_others
    }

    pub fn recall(&self) -> Option<usize> {
        percent_of(self.caught(), self.planted)
    }

    pub fn precision(&self) -> Option<usize> {
        percent_of(self.real_right, self.real_labelled)
    }

    /// Negative cases that fired are shown beside it but do not count: the target is about recall and precision.
    pub fn verdict(&self) -> String {
        let (recall, precision) = (self.recall(), self.precision());
        let is_info = self.weight == Some(INFO);
        if is_info && precision.is_some_and(|share| share < INFO_DROP_PERCENT) {
            return format!("below {INFO_DROP_PERCENT}% precision: drop it");
        }
        let below = [recall, precision]
            .into_iter()
            .any(|share| share.is_some_and(|share| share < TARGET_PERCENT));
        if below {
            return match self.weight {
                Some(INFO) => "below the target: stays Info",
                None => "below the target",
                Some(_) => "below the target: fix it or make it Info",
            }
            .to_owned();
        }
        if recall.is_some() && precision.is_some() {
            return "meets the target".to_owned();
        }
        format!(
            "{}; {}",
            measured("recall", recall),
            measured("precision on real code", precision)
        )
    }
}

fn measured(name: &str, share: Option<usize>) -> String {
    match share {
        Some(_) => format!("{name} meets the target"),
        None => format!("{name} not measured"),
    }
}

/// Whole percent, rounded down; none for an empty whole.
pub fn percent_of(part: usize, whole: usize) -> Option<usize> {
    (part * 100).checked_div(whole)
}

pub fn scores(cases: &[CaseOutcome], real: &[RealFinding]) -> Vec<CheckScore> {
    let mut scores: BTreeMap<&str, CheckScore> = BTreeMap::new();
    for case in cases {
        let score = scores.entry(&case.check).or_insert_with(|| CheckScore {
            check: case.check.clone(),
            ..CheckScore::default()
        });
        add_case(score, case);
    }
    for finding in real {
        if let Some(score) = scores.get_mut(finding.metric.as_str()) {
            add_real_finding(score, finding);
        }
    }
    scores.into_values().collect()
}

fn add_case(score: &mut CheckScore, case: &CaseOutcome) {
    if case.is_negative() {
        score.negative_cases += 1;
        score.negative_cases_fired += usize::from(!case.extra.is_empty());
    } else {
        score.planted += case.planted();
        score.caught_by_check += case.caught_by_check;
        score.caught_by_others += case.caught_by_others;
        score.extra_reports += case.extra.len();
    }
    score.weight = score.weight.max(case.heaviest);
}

fn add_real_finding(score: &mut CheckScore, finding: &RealFinding) {
    let weight = Severity::from_name(&finding.severity).map(Weight::Finding);
    score.weight = score.weight.max(weight);
    match &finding.label {
        Some(labelled) => {
            score.real_labelled += 1;
            score.real_right += usize::from(labelled.label == Label::Right);
        }
        None => score.real_unlabelled += 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(caught: usize, right: usize, weight: Option<Weight>) -> CheckScore {
        CheckScore {
            planted: 10,
            caught_by_check: caught,
            real_labelled: 10,
            real_right: right,
            weight,
            ..CheckScore::default()
        }
    }

    const WARNING: Option<Weight> = Some(Weight::Finding(Severity::Warning));

    #[test]
    fn verdicts_follow_the_target() {
        assert_eq!(score(9, 9, WARNING).verdict(), "meets the target");
        assert_eq!(
            score(8, 10, WARNING).verdict(),
            "below the target: fix it or make it Info"
        );
        assert_eq!(
            score(10, 8, Some(INFO)).verdict(),
            "below the target: stays Info"
        );
        assert_eq!(
            score(10, 6, Some(INFO)).verdict(),
            "below 70% precision: drop it"
        );
        assert_eq!(
            score(10, 6, Some(Weight::NeedsHuman)).verdict(),
            "below the target: fix it or make it Info"
        );
        assert_eq!(score(5, 10, None).verdict(), "below the target");
    }

    #[test]
    fn precision_without_labels_is_not_measured() {
        let unmeasured = CheckScore {
            real_labelled: 0,
            ..score(10, 0, Some(INFO))
        };
        assert_eq!(unmeasured.precision(), None);
        assert_eq!(
            unmeasured.verdict(),
            "recall meets the target; precision on real code not measured"
        );
    }

    #[test]
    fn a_check_with_only_negative_cases_has_no_recall() {
        let negatives_only = CheckScore {
            planted: 0,
            ..score(0, 10, WARNING)
        };
        assert_eq!(
            negatives_only.verdict(),
            "recall not measured; precision on real code meets the target"
        );
    }

    #[test]
    fn defects_caught_by_another_check_count_for_recall() {
        let shared = CheckScore {
            caught_by_others: 4,
            ..score(5, 10, Some(INFO))
        };
        assert_eq!(shared.recall(), Some(90));
    }

    #[test]
    fn percentages_are_rounded_down() {
        assert_eq!(percent_of(8, 9), Some(88));
        assert_eq!(percent_of(0, 0), None);
    }
}
