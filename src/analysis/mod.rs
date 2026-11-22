use crate::metrics::cognitive::cognitive_complexity;
use crate::metrics::cyclomatic::cyclomatic_complexity;
use crate::metrics::lines::{LineCounts, count_code_lines, count_lines};
use crate::metrics::nesting::max_nesting_depth;
use crate::syntax::functions::find_functions;
use crate::syntax::parameters::count_parameters;
use crate::syntax::parse_c;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

pub struct FileSummary {
    pub path: PathBuf,
    pub lines: LineCounts,
    pub functions: usize,
}

pub struct FunctionRow {
    pub file: PathBuf,
    pub name: String,
    pub line: usize,
    pub code_lines: usize,
    pub params: usize,
    pub cyclomatic: usize,
    pub cognitive: usize,
    pub nesting: usize,
}

pub fn read_source(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

pub fn summarize_file(path: &Path) -> Result<FileSummary> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let root = tree.root_node();
    let lines = count_lines(root, &source);
    let mut functions = Vec::new();
    find_functions(root, &source, &mut functions);
    Ok(FileSummary {
        path: path.to_path_buf(),
        lines,
        functions: functions.len(),
    })
}

pub fn function_rows(path: &Path) -> Result<Vec<FunctionRow>> {
    let source = read_source(path)?;
    let tree = parse_c(&source);
    let mut functions = Vec::new();
    find_functions(tree.root_node(), &source, &mut functions);

    let rows: Vec<FunctionRow> = functions
        .iter()
        .map(|f| FunctionRow {
            file: path.to_path_buf(),
            name: f.name.clone(),
            line: f.start_line,
            code_lines: count_code_lines(f.node),
            params: count_parameters(f.node, &source),
            cyclomatic: cyclomatic_complexity(f.node),
            cognitive: cognitive_complexity(f.node),
            nesting: max_nesting_depth(f.node),
        })
        .collect();

    Ok(rows)
}
