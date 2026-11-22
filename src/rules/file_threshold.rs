use super::{FileRule, Finding};
use crate::analysis::{FileSummary, FunctionRow};

pub struct FileThresholdRule {
    pub name: &'static str,
    pub label: &'static str,
    pub measure: fn(&FileSummary) -> usize,
    pub threshold: usize,
}

impl FileRule for FileThresholdRule {
    fn name(&self) -> &'static str {
        self.name
    }

    fn check(&self, file: &FileSummary, _rows: &[FunctionRow]) -> Option<Finding> {
        let value = (self.measure)(file);

        if value < self.threshold {
            return None;
        }

        Some(Finding {
            rule: self.name,
            file: file.path.clone(),
            function: None,
            line: 1,
            message: format!("{} {value} (threshold {})", self.label, self.threshold),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::lines::LineCounts;
    use std::path::PathBuf;

    fn summary(code: usize, functions: usize) -> FileSummary {
        FileSummary {
            path: PathBuf::from("big.c"),
            lines: LineCounts {
                total: code,
                blank: 0,
                comment: 0,
                code,
                bytes: 0,
            },
            functions,
        }
    }

    fn large_file() -> FileThresholdRule {
        FileThresholdRule {
            name: "Large File",
            label: "Code lines",
            measure: |f| f.lines.code,
            threshold: 600,
        }
    }

    #[test]
    fn large_file_at_threshold_is_a_finding() {
        let finding = large_file().check(&summary(600, 3), &[]).unwrap();
        assert_eq!(finding.rule, "Large File");
        assert!(finding.function.is_none());
        assert_eq!(finding.line, 1);
        assert_eq!(finding.message, "Code lines 600 (threshold 600)");
    }

    #[test]
    fn small_file_is_fine() {
        assert!(large_file().check(&summary(599, 3), &[]).is_none());
    }

    #[test]
    fn measure_picks_the_number() {
        let god_module = FileThresholdRule {
            name: "God Module",
            label: "Functions",
            measure: |f| f.functions,
            threshold: 40,
        };
        assert!(god_module.check(&summary(10, 40), &[]).is_some());
        assert!(god_module.check(&summary(10, 39), &[]).is_none());
    }
}
