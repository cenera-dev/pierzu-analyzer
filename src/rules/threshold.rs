use super::{Finding, FunctionRule};
use crate::analysis::FunctionRow;

pub struct ThresholdRule {
    pub name: &'static str,
    pub metric: &'static str,
    pub threshold: usize,
}

impl FunctionRule for ThresholdRule {
    fn name(&self) -> &'static str {
        self.name
    }

    fn check(&self, row: &FunctionRow) -> Option<Finding> {
        let value = row.value(self.metric)?;
        if value < self.threshold {
            return None;
        }
        Some(Finding {
            rule: self.name,
            file: row.file.clone(),
            function: Some(row.name.clone()),
            line: row.line,
            message: format!("{} {value} (threshold {})", self.metric, self.threshold),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::MetricValue;
    use crate::metrics::cyclomatic::Cyclomatic;
    use std::path::PathBuf;

    fn row_with(name: &'static str, value: usize) -> FunctionRow {
        FunctionRow {
            file: PathBuf::from("a.c"),
            name: "f".to_string(),
            line: 3,
            metrics: vec![MetricValue { name, value }],
        }
    }

    fn complex_method() -> ThresholdRule {
        ThresholdRule {
            name: "Complex Method",
            metric: Cyclomatic::NAME,
            threshold: 9,
        }
    }

    #[test]
    fn complex_method_at_threshold_is_a_finding() {
        let rule = complex_method();
        let finding = rule.check(&row_with(Cyclomatic::NAME, 9)).unwrap();
        assert_eq!(finding.rule, "Complex Method");
        assert_eq!(finding.function.as_deref().unwrap_or("-"), "f");
        assert_eq!(finding.line, 3);
        assert_eq!(finding.message, "Cyclomatic 9 (threshold 9)");
    }

    #[test]
    fn complex_method_below_threshold_is_fine() {
        let rule = complex_method();
        assert!(rule.check(&row_with(Cyclomatic::NAME, 8)).is_none());
    }

    #[test]
    fn complex_method_without_cyclomatic_is_fine() {
        let rule = complex_method();
        assert!(rule.check(&row_with("Lines", 100)).is_none());
    }
}
