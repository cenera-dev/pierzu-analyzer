use crate::metrics::FunctionMetric;
use crate::metrics::all_metrics;
use crate::metrics::cognitive::cognitive_complexity;
use crate::metrics::cyclomatic::cyclomatic_complexity;
use crate::metrics::lines::{LineCounts, count_code_lines, count_lines};
use crate::metrics::nesting::max_nesting_depth;
use crate::syntax::functions::find_functions;
use crate::syntax::parameters::parameters;
use crate::syntax::parse_c;
use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
pub struct FileSummary {
    pub path: PathBuf,
    pub lines: LineCounts,
    pub functions: usize,
}

pub struct MetricValue {
    pub name: &'static str,
    pub value: usize,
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
    pub metrics: Vec<MetricValue>,
}

impl FunctionRow {
    pub fn value(&self, name: &str) -> Option<usize> {
        self.metrics
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.value)
    }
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

    let metrics: Vec<Box<dyn FunctionMetric>> = all_metrics();
    let mut functions = Vec::new();
    find_functions(tree.root_node(), &source, &mut functions);

    let rows: Vec<FunctionRow> = functions
        .iter()
        .map(|f| FunctionRow {
            file: path.to_path_buf(),
            name: f.name.clone(),
            line: f.start_line,
            code_lines: count_code_lines(f.node),
            params: parameters(f.node, &source).len(),
            cyclomatic: cyclomatic_complexity(f.node),
            cognitive: cognitive_complexity(f.node),
            nesting: max_nesting_depth(f.node),
            metrics: metrics
                .iter()
                .map(|m| MetricValue {
                    name: m.name(),
                    value: m.measure(f.node, &source),
                })
                .collect(),
        })
        .collect();

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_finds_a_metric_by_name() {
        let row = FunctionRow {
            file: PathBuf::from("a.c"),
            name: "f".to_string(),
            line: 1,
            code_lines: 0,
            params: 0,
            cyclomatic: 0,
            cognitive: 0,
            nesting: 0,
            metrics: vec![
                MetricValue {
                    name: "Cognitive",
                    value: 4,
                },
                MetricValue {
                    name: "Lines",
                    value: 12,
                },
            ],
        };
        assert_eq!(row.value("Lines"), Some(12));
        assert_eq!(row.value("Nope"), None);
    }
}
