//! The 1–100 health score of each file and of the project, computed from findings.

use crate::{Finding, RepoPath, Severity};
use std::collections::HashMap;

pub const BEST_SCORE: u32 = 100;
const WORST_SCORE: u32 = 1;
const ERROR_COST: u32 = 10;
const WARNING_COST: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHealth {
    pub file: RepoPath,
    /// Production lines of code (test code left out): the file's weight in the project score.
    pub lines_of_code: usize,
    pub score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    /// In the order the files were given.
    pub files: Vec<FileHealth>,
    pub score: u32,
}

impl Health {
    /// Scores each `(file, production lines of code)` from its findings, then the project: the files' average
    /// weighted by lines of code, rounded down so that only a project without a costly finding in its code scores
    /// 100. Files without production code (test files) weigh nothing; a project without lines of code scores 100.
    /// `files` must be in path order (discovery order), so reports list them the same way on every run.
    pub fn new<'a>(
        files: impl IntoIterator<Item = (RepoPath, usize)>,
        findings: impl IntoIterator<Item = &'a Finding>,
    ) -> Self {
        let mut costs: HashMap<&RepoPath, u32> = HashMap::new();
        for finding in findings {
            let file_cost = costs.entry(finding.file()).or_default();
            *file_cost = file_cost.saturating_add(cost(finding.severity()));
        }
        let files: Vec<FileHealth> = files
            .into_iter()
            .map(|(file, lines_of_code)| {
                let file_cost = costs.get(&file).copied().unwrap_or(0);
                let score = BEST_SCORE.saturating_sub(file_cost).max(WORST_SCORE);
                FileHealth {
                    file,
                    lines_of_code,
                    score,
                }
            })
            .collect();
        let score = project_score(&files);
        Self { files, score }
    }
}

fn cost(severity: Severity) -> u32 {
    match severity {
        Severity::Error => ERROR_COST,
        Severity::Warning => WARNING_COST,
        Severity::Info => 0,
    }
}

fn weight(file: &FileHealth) -> u64 {
    u64::try_from(file.lines_of_code).unwrap_or(u64::MAX)
}

fn project_score(files: &[FileHealth]) -> u32 {
    let total: u64 = files.iter().map(weight).sum();
    if total == 0 {
        return BEST_SCORE;
    }
    let weighted: u64 = files
        .iter()
        .map(|file| u64::from(file.score) * weight(file))
        .sum();
    let average = weighted / total;
    u32::try_from(average).unwrap_or(BEST_SCORE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FindingBasics, Location};

    fn finding(file: &str, severity: Severity) -> Finding {
        let location = Location {
            unit: "crate::f".to_owned(),
            file: RepoPath::new(file).unwrap(),
            line: 1,
        };
        Finding::measured(
            FindingBasics {
                metric: "cyclomatic_complexity",
                metric_version: 1,
                location,
                severity,
                message: String::new(),
            },
            "",
            1.0,
            None,
        )
    }

    fn health(files: &[(&str, usize)], findings: &[Finding]) -> Health {
        let files = files
            .iter()
            .map(|&(file, lines_of_code)| (RepoPath::new(file).unwrap(), lines_of_code));
        Health::new(files, findings)
    }

    fn scores(health: &Health) -> Vec<u32> {
        health.files.iter().map(|file| file.score).collect()
    }

    #[test]
    fn errors_cost_ten_warnings_three_and_info_nothing() {
        let findings = [
            finding("a.rs", Severity::Error),
            finding("a.rs", Severity::Warning),
            finding("a.rs", Severity::Info),
            finding("b.rs", Severity::Warning),
            finding("b.rs", Severity::Warning),
        ];
        let health = health(&[("a.rs", 1), ("b.rs", 1), ("c.rs", 1)], &findings);
        assert_eq!(scores(&health), [87, 94, 100]);
    }

    #[test]
    fn a_file_never_scores_below_one() {
        let findings = vec![finding("a.rs", Severity::Error); 15];
        assert_eq!(scores(&health(&[("a.rs", 10)], &findings)), [1]);
    }

    #[test]
    fn the_project_score_is_weighted_by_lines_of_code() {
        let findings = [finding("big.rs", Severity::Error)];
        let project = health(
            &[("big.rs", 300), ("small.rs", 100), ("test.rs", 0)],
            &findings,
        );
        assert_eq!(project.score, 92);
        let rounded = health(&[("big.rs", 1), ("small.rs", 19_999)], &findings);
        assert_eq!(
            rounded.score, 99,
            "a finding never rounds up to a perfect score"
        );
    }

    #[test]
    fn a_project_without_code_scores_one_hundred() {
        let findings = [finding("t.rs", Severity::Error)];
        assert_eq!(health(&[("t.rs", 0)], &findings).score, BEST_SCORE);
        assert_eq!(health(&[], &[]).score, BEST_SCORE);
    }
}
