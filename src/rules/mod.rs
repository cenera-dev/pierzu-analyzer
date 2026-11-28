pub mod brain_method;
pub mod file_threshold;
pub mod overall_complexity;
pub mod threshold;

use crate::analysis::FileSummary;
use crate::analysis::FunctionRow;
use crate::metrics::cognitive::Cognitive;
use crate::metrics::cyclomatic::Cyclomatic;
use crate::metrics::lines::CodeLines;
use crate::metrics::nesting::Nesting;
use crate::metrics::parameters::Parameters;
use brain_method::BrainMethod;
use file_threshold::FileThresholdRule;
use overall_complexity::OverallComplexity;
use std::path::PathBuf;
use threshold::ThresholdRule;

pub struct Finding {
    pub rule: &'static str,
    pub file: PathBuf,
    pub function: Option<String>,
    pub line: usize,
    pub message: String,
}

impl Finding {
    /// A finding about one function.
    pub fn in_function(rule: &'static str, row: &FunctionRow, message: String) -> Self {
        Self {
            rule,
            file: row.file.clone(),
            function: Some(row.name.clone()),
            line: row.line,
            message,
        }
    }
    /// A finding about a whole file (no function, line 1).
    pub fn in_file(rule: &'static str, file: &FileSummary, message: String) -> Self {
        Self {
            rule,
            file: file.path.clone(),
            function: None,
            line: 1,
            message,
        }
    }
}

/// `Sync`: one list of rules is shared by all the threads of `analyze_path`.
pub trait FunctionRule: Sync {
    fn name(&self) -> &'static str;
    fn check(&self, row: &FunctionRow) -> Option<Finding>;
}

/// `Sync`: one list of rules is shared by all the threads of `analyze_path`.
pub trait FileRule: Sync {
    fn name(&self) -> &'static str;
    fn check(&self, file: &FileSummary, rows: &[FunctionRow]) -> Option<Finding>;
}

pub fn check_file(
    rules: &[Box<dyn FileRule>],
    file: &FileSummary,
    rows: &[FunctionRow],
) -> Vec<Finding> {
    rules.iter().filter_map(|r| r.check(file, rows)).collect()
}

pub fn check_functions(rules: &[Box<dyn FunctionRule>], rows: &[FunctionRow]) -> Vec<Finding> {
    let mut findings = Vec::new();

    for row in rows {
        for rule in rules {
            if let Some(finding) = rule.check(row) {
                findings.push(finding);
            }
        }
    }
    findings
}

pub fn function_rules() -> Vec<Box<dyn FunctionRule>> {
    vec![
        Box::new(ThresholdRule {
            name: "Complex Method",
            metric: Cyclomatic::NAME,
            threshold: 9,
        }),
        Box::new(ThresholdRule {
            name: "Cognitive Complexity",
            metric: Cognitive::NAME,
            threshold: 15,
        }),
        Box::new(ThresholdRule {
            name: "Deep Nesting",
            metric: Nesting::NAME,
            threshold: 4,
        }),
        Box::new(ThresholdRule {
            name: "Large Method",
            metric: CodeLines::NAME,
            threshold: 70,
        }),
        Box::new(ThresholdRule {
            name: "Excess Arguments",
            metric: Parameters::NAME,
            threshold: 5,
        }),
        Box::new(BrainMethod {
            lines_threshold: 70,
            complexity_threshold: 15,
        }),
    ]
}

pub fn file_rules() -> Vec<Box<dyn FileRule>> {
    vec![
        Box::new(FileThresholdRule {
            name: "Large File",
            label: "Code lines",
            measure: |f| f.lines.code,
            threshold: 600,
        }),
        Box::new(FileThresholdRule {
            name: "God Module",
            label: "Functions",
            measure: |f| f.functions,
            threshold: 40,
        }),
        Box::new(OverallComplexity { threshold: 4 }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::row;

    #[test]
    fn check_functions_runs_every_rule_on_every_row() {
        let rows = vec![
            row("smelly", &[(Cyclomatic::NAME, 12), (Parameters::NAME, 6)]),
            row("clean", &[(Cyclomatic::NAME, 1)]),
        ];
        let findings = check_functions(&function_rules(), &rows);
        let rules: Vec<&str> = findings.iter().map(|f| f.rule).collect();
        assert_eq!(rules, ["Complex Method", "Excess Arguments"]);
        assert!(
            findings
                .iter()
                .all(|f| f.function.as_deref().unwrap_or("-") == "smelly")
        );
    }

    #[test]
    fn rule_names_are_unique() {
        let mut names: Vec<&str> = function_rules().iter().map(|r| r.name()).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
