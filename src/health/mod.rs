use crate::rules::Finding;
use std::collections::HashMap;
use std::path::PathBuf;

pub const MAX_SCORE: usize = 100;
pub const MIN_SCORE: usize = 1;

pub struct FileHealth {
    pub path: PathBuf,
    pub code_lines: usize,
    pub score: usize,
}

pub fn rule_penalty(count: usize) -> usize {
    let mut penalty = 0;
    let mut cost = 10;

    for _ in 0..count {
        penalty += cost;
        cost /= 2;
    }
    penalty
}

pub fn file_score(findings: &[Finding]) -> usize {
    let mut counts: HashMap<&str, usize> = HashMap::new();

    for f in findings {
        *counts.entry(f.rule).or_insert(0) += 1;
    }

    let total: usize = counts.values().map(|&count| rule_penalty(count)).sum();
    MAX_SCORE.saturating_sub(total).max(MIN_SCORE)
}

pub fn project_score(files: &[FileHealth]) -> usize {
    // total_lines: sum of f.code_lines   (iter().map(...).sum(), like print_summary's totals)
    let total_lines: usize = files.iter().map(|f| f.code_lines).sum();
    if total_lines == 0 {
        return MAX_SCORE;
    }

    let weighted: usize = files.iter().map(|f| f.code_lines * f.score).sum();
    weighted / total_lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn finding(rule: &'static str) -> Finding {
        Finding {
            rule,
            file: PathBuf::from("a.c"),
            function: Some("f".to_string()),
            line: 1,
            message: String::new(),
        }
    }

    fn file(score: usize, code_lines: usize) -> FileHealth {
        FileHealth {
            path: PathBuf::from("a.c"),
            code_lines,
            score,
        }
    }

    #[test]
    fn penalty_halves_with_each_finding() {
        assert_eq!(rule_penalty(0), 0);
        assert_eq!(rule_penalty(1), 10);
        assert_eq!(rule_penalty(2), 15);
        assert_eq!(rule_penalty(3), 17);
        assert_eq!(rule_penalty(50), 18);
    }

    #[test]
    fn clean_file_scores_hundred() {
        assert_eq!(file_score(&[]), 100);
    }

    #[test]
    fn penalties_add_up_per_rule() {
        let findings = [
            finding("Complex Method"),
            finding("Complex Method"),
            finding("Deep Nesting"),
        ];
        assert_eq!(file_score(&findings), 75);
    }

    #[test]
    fn score_never_below_one() {
        let mut findings: Vec<Finding> = Vec::new();
        for rule in ["A", "B", "C", "D", "E", "F"] {
            for _ in 0..3 {
                findings.push(finding(rule));
            }
        }

        assert_eq!(file_score(&findings), 1);
    }

    #[test]
    fn project_score_is_weighted_by_lines() {
        // (100 * 100 + 60 * 300) / 400 = 70
        assert_eq!(project_score(&[file(100, 100), file(60, 300)]), 70);
    }

    #[test]
    fn empty_project_scores_hundred() {
        assert_eq!(project_score(&[]), 100);
    }
}
