use crate::analysis::{FileSummary, FunctionRow};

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

pub fn print_functions(rows: &[FunctionRow]) {
    println!(
        "{:<16} {:<26} {:>9} {:>10} {:>7} {:>6} {:>5}",
        "Function", "Location", "Cognitive", "Cyclomatic", "Nesting", "Params", "Lines"
    );
    for s in rows {
        let location = format!("{}:{}", s.file.display(), s.line);
        println!(
            "{:<16} {:<26} {:>9} {:>10} {:>7} {:>6} {:>5}",
            s.name, location, s.cognitive, s.cyclomatic, s.nesting, s.params, s.code_lines
        );
    }
}
