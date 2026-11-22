use anyhow::{Context, Result};
use pierzu::analysis::{FunctionRow, read_source};
use pierzu::debug::print_tree;
use pierzu::metrics::cognitive::Cognitive;
use pierzu::metrics::cyclomatic::Cyclomatic;
use pierzu::project::{ProjectReport, analyze_path};
use pierzu::report::terminal::{print_findings, print_functions, print_health, print_summary};
use pierzu::syntax::{Language, parse};
use std::path::Path;

pub fn analyze(path: &Path) -> Result<()> {
    let report = analyze_path(path)?;
    warn_skipped(&report);
    print_summary(&report);
    print_findings(&report);
    print_health(&report);
    Ok(())
}

pub fn functions(path: &Path) -> Result<()> {
    let report = analyze_path(path)?;
    warn_skipped(&report);

    let mut rows: Vec<FunctionRow> = report.files.into_iter().flat_map(|f| f.rows).collect();
    rows.sort_by(|a, b| {
        b.value(Cognitive::NAME)
            .cmp(&a.value(Cognitive::NAME))
            .then(b.value(Cyclomatic::NAME).cmp(&a.value(Cyclomatic::NAME)))
    });
    print_functions(&rows);
    Ok(())
}

pub fn show_tree(path: &Path) -> Result<()> {
    let language = Language::from_path(path)
        .with_context(|| format!("unsupported file type: {}", path.display()))?;

    let source = read_source(path)?;
    let tree = parse(language, &source);
    let root = tree.root_node();
    print_tree(root, None, &source, 0);
    Ok(())
}

fn warn_skipped(report: &ProjectReport) {
    for err in &report.skipped {
        eprintln!("warning {err:#}");
    }
}
