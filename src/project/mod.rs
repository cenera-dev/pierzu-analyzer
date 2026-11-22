use crate::analysis::{FileAnalysis, FileSummary, FunctionRow, analyze_file};
use crate::health::{FileHealth, file_score, project_score};
use crate::rules::{Finding, all_rules, check_all, check_file, file_rules};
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

    let rules = all_rules();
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

        let mut findings = check_all(&rules, &rows);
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
