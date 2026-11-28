use crate::analysis::{FileSummary, FunctionRow};
use crate::project::ProjectReport;

/// Wide enough for the "File" header and the longest path, so long paths don't push the columns out of line.
fn path_width(report: &ProjectReport) -> usize {
    report
        .files
        .iter()
        .map(|f| f.summary.path.display().to_string().len())
        .max()
        .unwrap_or(0)
        .max("File".len())
}

pub fn print_summary(report: &ProjectReport) {
    let summaries: Vec<&FileSummary> = report.files.iter().map(|f| &f.summary).collect();
    let w = path_width(report);
    println!(
        "{:<w$} {:>6} {:>6} {:>8} {:>6} {:>10}",
        "File", "Lines", "Code", "Comment", "Blank", "Functions"
    );
    for s in &summaries {
        println!(
            "{:<w$} {:>6} {:>6} {:>8} {:>6} {:>10}",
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
        "{:<w$} {:>6} {:>6} {:>8} {:>6} {:>10}",
        "Total",
        total_lines,
        total_lines_code,
        total_lines_comment,
        total_lines_blank,
        total_functions
    );

    println!(
        "Total files {}. Skipped files: {}",
        summaries.len(),
        report.skipped.len()
    );
}

pub fn print_findings(report: &ProjectReport) {
    let count: usize = report.files.iter().map(|f| f.findings.len()).sum();
    if count == 0 {
        println!("No findings");
        return;
    }
    println!();
    println!(
        "{:<22} {:<16} {:<26} Details",
        "Rule", "Function", "Location"
    );

    for finding in report.files.iter().flat_map(|f| &f.findings) {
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

pub fn print_health(report: &ProjectReport) {
    let w = path_width(report);
    println!();
    println!("{:<w$} {:>6}", "File", "Health");

    for file in &report.files {
        println!(
            "{:<w$} {:>6}",
            file.summary.path.display(),
            file.health.score
        );
    }

    println!("Project health: {}", report.score);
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
