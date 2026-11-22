use crate::analysis::{FileAnalysis, FileSummary, FunctionRow, analyze_file};
use crate::health::{FileHealth, file_score, project_score};
use crate::rules::{Finding, check_file, check_functions, file_rules, function_rules};
use crate::walk::find_source_files;
use anyhow::{Result, bail};
use std::path::Path;

/// One analyzed file: what was measured, what is wrong, and its score.
pub struct FileReport {
    pub summary: FileSummary,
    pub rows: Vec<FunctionRow>,
    pub findings: Vec<Finding>,
    pub health: FileHealth,
}

pub struct ProjectReport {
    pub files: Vec<FileReport>,
    /// Files that could not be read; the caller decides how to show them.
    pub skipped: Vec<anyhow::Error>,
    pub score: usize,
}

pub fn analyze_path(path: &Path) -> Result<ProjectReport> {
    if !path.exists() {
        bail!("path not found: {}", path.display());
    }

    let function_rules = function_rules();
    let file_rules = file_rules();
    let mut files = Vec::new();
    let mut skipped = Vec::new();

    for file in find_source_files(path) {
        let FileAnalysis { summary, rows } = match analyze_file(&file) {
            Ok(analysis) => analysis,
            Err(err) => {
                skipped.push(err);
                continue;
            }
        };

        let mut findings = check_functions(&function_rules, &rows);
        findings.extend(check_file(&file_rules, &summary, &rows));
        let health = FileHealth {
            code_lines: summary.lines.code,
            score: file_score(&findings),
        };

        files.push(FileReport {
            summary,
            rows,
            findings,
            health,
        });
    }

    let healths: Vec<FileHealth> = files.iter().map(|f| f.health).collect();
    Ok(ProjectReport {
        score: project_score(&healths),
        files,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_a_smelly_file_end_to_end() {
        let report = analyze_path(Path::new("samples/smelly.c")).unwrap();
        assert_eq!(report.files.len(), 1);
        assert!(report.skipped.is_empty());

        let file = &report.files[0];
        assert_eq!(file.rows.len(), 2);
        let rules: Vec<&str> = file.findings.iter().map(|f| f.rule).collect();
        assert_eq!(
            rules,
            [
                "Complex Method",
                "Cognitive Complexity",
                "Deep Nesting",
                "Excess Arguments",
                "Overall Complexity"
            ]
        );
        assert_eq!(file.health.score, 50);
        assert_eq!(report.score, 50);
    }

    #[test]
    fn unreadable_files_are_skipped_not_fatal() {
        let report = analyze_path(Path::new("samples/bad.c")).unwrap();
        assert!(report.files.is_empty());
        assert_eq!(report.skipped.len(), 1);
    }

    #[test]
    fn missing_path_is_an_error() {
        assert!(analyze_path(Path::new("samples/nope")).is_err());
    }
}
