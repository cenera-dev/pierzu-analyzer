use crate::analysis::{FileSummary, FunctionRow};
use crate::health::{FileHealth, project_score};
use crate::rules::Finding;

pub fn print_summary(summaries: &[FileSummary], skipped: usize) {
    println!(
        "{:<30} {:>6} {:>6} {:>8} {:>6} {:>10}",
        "File", "Lines", "Code", "Comment", "Blank", "Functions"
    );
    for s in summaries {
        println!(
            "{:<30} {:>6} {:>6} {:>8} {:>6} {:>10}",
            s.path.display(),
            s.lines.total,
            s.lines.code,
            s.lines.comment,
            s.lines.blank,
            s.functions
        );
    }

    let total_lines: usize = summaries.iter().map(|x| x.lines.total).sum();
    let total_lines_code: usize = summaries.iter().map(|x| x.lines.code).sum();
    let total_lines_comment: usize = summaries.iter().map(|x| x.lines.comment).sum();
    let total_lines_blank: usize = summaries.iter().map(|x| x.lines.blank).sum();
    let total_functions: usize = summaries.iter().map(|x| x.functions).sum();

    println!(
        "{:<30} {:>6} {:>6} {:>8} {:>6} {:>10}",
        "Total",
        total_lines,
        total_lines_code,
        total_lines_comment,
        total_lines_blank,
        total_functions
    );

    println!("Total files {}. Skipped files: {skipped}", summaries.len());
}

pub fn print_findings(findings: &[Finding]) {
    if findings.is_empty() {
        println!("No findings");
        return;
    }
    println!();
    println!(
        "{:<22} {:<16} {:<26} Details",
        "Rule", "Function", "Location"
    );

    for finding in findings {
        let location = format!("{}:{}", finding.file.display(), finding.line);
        println!(
            "{:<22} {:<16} {:<26} {}",
            finding.rule,
            finding.function.as_deref().unwrap_or("-"),
            location,
            finding.message
        );
    }
}

pub fn print_health(files: &[FileHealth]) {
    println!();
    println!("{:<30} {:>6}", "File", "Health");

    for file in files {
        println!("{:<30} {:>6}", file.path.display(), file.score);
    }

    println!("Project health: {}", project_score(files));
}

pub fn print_functions(rows: &[FunctionRow]) {
    let Some(first) = rows.first() else {
        println!("No functions found.");
        return;
    };

    let mut header = format!("{:<16} {:<26}", "Function", "Location");
    for m in &first.metrics {
        header.push_str(&format!(" {}", m.name));
    }
    println!("{header}");

    for row in rows {
        let location = format!("{}:{}", row.file.display(), row.line);
        let mut line = format!("{:<16} {:<26}", row.name, location);
        for m in &row.metrics {
            line.push_str(&format!(" {:>width$}", m.value, width = m.name.len()));
        }
        println!("{line}");
    }
}
