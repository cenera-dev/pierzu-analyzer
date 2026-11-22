use anyhow::{Result, bail};
use pierzu::analysis::{FileSummary, FunctionRow, function_rows, read_source, summarize_file};
use pierzu::debug::print_tree;
use pierzu::parse::parse_c;
use pierzu::walk::find_source_files;
use std::path::Path;

pub fn analyze(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("path not found: {}", path.display());
    }

    let mut summaries: Vec<FileSummary> = Vec::new();
    let mut skipped = 0;
    for file in find_source_files(path) {
        match summarize_file(&file) {
            Ok(summary) => summaries.push(summary),
            Err(err) => {
                eprintln!("warning {err:#}");
                skipped += 1;
            }
        }
    }
    print_summary(&summaries, skipped);
    Ok(())
}

pub fn functions(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("path not found: {}", path.display());
    }

    let mut rows: Vec<FunctionRow> = Vec::new();
    for file in find_source_files(path) {
        match function_rows(&file) {
            Ok(file_rows) => rows.extend(file_rows),
            Err(err) => {
                eprintln!("warning {err:#}");
            }
        }
    }
    rows.sort_by(|a, b| {
        b.cognitive
            .cmp(&a.cognitive)
            .then(b.cyclomatic.cmp(&a.cyclomatic))
    });
    print_functions(&rows);
    Ok(())
}

pub fn show_tree(path: &Path) -> Result<()> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let root = tree.root_node();
    print_tree(root, None, &source, 0);
    Ok(())
}

fn print_summary(summaries: &[FileSummary], skipped: usize) {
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

fn print_functions(rows: &[FunctionRow]) {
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
