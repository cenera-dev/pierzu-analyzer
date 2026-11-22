pub mod brain_method;
pub mod threshold;

use crate::analysis::FunctionRow;
use crate::metrics::cognitive::Cognitive;
use crate::metrics::cyclomatic::Cyclomatic;
use crate::metrics::lines::CodeLines;
use crate::metrics::nesting::Nesting;
use crate::metrics::parameters::Parameters;
use brain_method::BrainMethod;
use std::path::PathBuf;
use threshold::ThresholdRule;

pub struct Finding {
    pub rule: &'static str,
    pub file: PathBuf,
    pub function: String,
    pub line: usize,
    pub message: String,
}

pub trait Rule {
    fn name(&self) -> &'static str;
    fn check(&self, row: &FunctionRow) -> Option<Finding>;
}

pub fn all_rules() -> Vec<Box<dyn Rule>> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_names_are_unique() {
        let mut names: Vec<&str> = all_rules().iter().map(|r| r.name()).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
