use super::{Finding, FunctionRule};
use crate::analysis::FunctionRow;
use crate::metrics::cyclomatic::Cyclomatic;
use crate::metrics::lines::CodeLines;

pub struct BrainMethod {
    pub lines_threshold: usize,
    pub complexity_threshold: usize,
}

impl BrainMethod {
    pub const NAME: &str = "Brain Method";
}

impl FunctionRule for BrainMethod {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn check(&self, row: &FunctionRow) -> Option<Finding> {
        let value_lines = row.value(CodeLines::NAME)?;
        let value_cyclomatic = row.value(Cyclomatic::NAME)?;
        if value_lines < self.lines_threshold || value_cyclomatic < self.complexity_threshold {
            return None;
        }
        Some(Finding {
            rule: Self::NAME,
            file: row.file.clone(),
            function: Some(row.name.clone()),
            line: row.line,
            message: format!(
                "{} {value_lines} (threshold {}), {} {value_cyclomatic} (threshold {})",
                CodeLines::NAME,
                self.lines_threshold,
                Cyclomatic::NAME,
                self.complexity_threshold
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::MetricValue;
    use std::path::PathBuf;

    fn row_with(lines: usize, complexity: usize) -> FunctionRow {
        FunctionRow {
            file: PathBuf::from("a.c"),
            name: "f".to_string(),
            line: 3,
            metrics: vec![
                MetricValue {
                    name: CodeLines::NAME,
                    value: lines,
                },
                MetricValue {
                    name: Cyclomatic::NAME,
                    value: complexity,
                },
            ],
        }
    }

    fn brain_method() -> BrainMethod {
        BrainMethod {
            lines_threshold: 70,
            complexity_threshold: 15,
        }
    }

    #[test]
    fn large_and_complex_is_a_finding() {
        let finding = brain_method().check(&row_with(80, 20)).unwrap();
        assert_eq!(finding.rule, "Brain Method");
        assert_eq!(
            finding.message,
            "Lines 80 (threshold 70), Cyclomatic 20 (threshold 15)"
        );
    }

    #[test]
    fn large_but_simple_is_fine() {
        let finding = brain_method().check(&row_with(80, 5));
        assert!(finding.is_none());
    }

    #[test]
    fn complex_but_small_is_fine() {
        let finding = brain_method().check(&row_with(30, 20));
        assert!(finding.is_none());
    }
}
