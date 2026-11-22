use super::{Finding, Rule};
use crate::analysis::FunctionRow;
use crate::metrics::cyclomatic::Cyclomatic;

pub struct ComplexMethod {
    pub threshold: usize,
}

impl ComplexMethod {
    pub const NAME: &str = "Complex Method";
}

impl Rule for ComplexMethod {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn check(&self, row: &FunctionRow) -> Option<Finding> {
        let value = row.value(Cyclomatic::NAME)?;
        if value < self.threshold {
            return None;
        }
        Some(Finding {
            rule: Self::NAME,
            file: row.file.clone(),
            function: row.name.clone(),
            line: row.line,
            message: format!(
                "cyclomatic complexity {value} (threshold {})",
                self.threshold
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::MetricValue;
    use std::path::PathBuf;

    fn row_with(name: &'static str, value: usize) -> FunctionRow {
        FunctionRow {
            file: PathBuf::from("a.c"),
            name: "f".to_string(),
            line: 3,
            metrics: vec![MetricValue { name, value }],
        }
    }

    #[test]
    fn complex_method_at_threshold_is_a_finding() {
        let rule = ComplexMethod { threshold: 9 };
        let finding = rule.check(&row_with(Cyclomatic::NAME, 9)).unwrap();
        assert_eq!(finding.rule, "Complex Method");
        assert_eq!(finding.function, "f");
        assert_eq!(finding.line, 3);
        assert_eq!(finding.message, "cyclomatic complexity 9 (threshold 9)");
    }

    #[test]
    fn complex_method_below_threshold_is_fine() {
        let rule = ComplexMethod { threshold: 9 };
        assert!(rule.check(&row_with(Cyclomatic::NAME, 8)).is_none());
    }

    #[test]
    fn complex_method_without_cyclomatic_is_fine() {
        let rule = ComplexMethod { threshold: 9 };
        assert!(rule.check(&row_with("Lines", 100)).is_none());
    }
}
