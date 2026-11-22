use anyhow::{Result, bail};
use pierzu::analysis::{FileSummary, FunctionRow, function_rows, read_source, summarize_file};
use pierzu::debug::print_tree;
use pierzu::metrics::cognitive::Cognitive;
use pierzu::metrics::cyclomatic::Cyclomatic;
use pierzu::report::terminal::{print_findings, print_functions, print_summary};
use pierzu::rules::{all_rules, check_all};
use pierzu::syntax::parse_c;
use pierzu::walk::find_source_files;
use std::path::Path;

pub fn analyze(path: &Path) -> Result<()> {
    if !path.exists() {
        bail!("path not found: {}", path.display());
    }

    let mut summaries: Vec<FileSummary> = Vec::new();
    let mut skipped = 0;
    let rules = all_rules();
    let mut findings = Vec::new();

    for file in find_source_files(path) {
        match summarize_file(&file) {
            Ok(summary) => summaries.push(summary),
            Err(err) => {
                eprintln!("warning {err:#}");
                skipped += 1;
            }
        }

        if let Ok(rows) = function_rows(&file) {
            findings.extend(check_all(&rules, &rows));
        }
    }
    print_summary(&summaries, skipped);
    print_findings(&findings);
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
        b.value(Cognitive::NAME)
            .cmp(&a.value(Cognitive::NAME))
            .then(b.value(Cyclomatic::NAME).cmp(&a.value(Cyclomatic::NAME)))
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
