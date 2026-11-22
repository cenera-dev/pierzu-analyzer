use super::{FileRule, Finding};
use crate::analysis::{FileSummary, FunctionRow};
use crate::metrics::cyclomatic::Cyclomatic;

pub struct OverallComplexity {
    pub threshold: usize,
}

impl OverallComplexity {
    pub const NAME: &str = "Overall Complexity";
}

impl FileRule for OverallComplexity {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn check(&self, file: &FileSummary, rows: &[FunctionRow]) -> Option<Finding> {
        let values: Vec<usize> = rows
            .iter()
            .filter_map(|r| r.value(Cyclomatic::NAME))
            .collect();

        if values.is_empty() {
            return None;
        }
        let total: usize = values.iter().sum();
        if total < self.threshold * values.len() {
            return None;
        }
        Some(Finding::in_file(
            Self::NAME,
            file,
            format!(
                "Average {} {} (threshold {})",
                Cyclomatic::NAME,
                total / values.len(),
                self.threshold
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{row, summary};

    fn rows(cyclomatic: &[usize]) -> Vec<FunctionRow> {
        cyclomatic
            .iter()
            .map(|&value| row("f", &[(Cyclomatic::NAME, value)]))
            .collect()
    }

    #[test]
    fn average_at_threshold_is_a_finding() {
        let rule = OverallComplexity { threshold: 4 };
        let finding = rule.check(&summary(0, 0), &rows(&[2, 6])).unwrap();
        assert_eq!(finding.message, "Average Cyclomatic 4 (threshold 4)");
    }

    #[test]
    fn average_below_threshold_is_fine() {
        let rule = OverallComplexity { threshold: 4 };
        assert!(rule.check(&summary(0, 0), &rows(&[2, 5])).is_none());
    }

    #[test]
    fn file_without_functions_is_fine() {
        let rule = OverallComplexity { threshold: 4 };
        assert!(rule.check(&summary(0, 0), &[]).is_none());
    }
}
