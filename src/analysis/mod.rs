use crate::metrics::all_metrics;
use crate::metrics::lines::{LineCounts, count_lines};
use crate::syntax::functions::find_functions;
use crate::syntax::{Language, parse};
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

pub struct FileAnalysis {
    pub summary: FileSummary,
    pub rows: Vec<FunctionRow>,
}

pub fn analyze_file(path: &Path) -> Result<FileAnalysis> {
    let language = Language::from_path(path)
        .with_context(|| format!("unsupported file type: {}", path.display()))?;

    let source = read_source(path)?;
    let syntax = language.syntax();
    let tree = parse(language, &source);
    let root = tree.root_node();

    let mut functions = Vec::new();
    find_functions(syntax, root, &source, &mut functions);

    let summary = FileSummary {
        path: path.to_path_buf(),
        lines: count_lines(syntax, root, &source),
        functions: functions.len(),
    };

    let metrics = all_metrics();
    let rows: Vec<FunctionRow> = functions
        .iter()
        .map(|f| FunctionRow {
            file: path.to_path_buf(),
            name: f.name.clone(),
            line: f.start_line,
            metrics: metrics
                .iter()
                .map(|m| MetricValue {
                    name: m.name(),
                    value: m.measure(syntax, f.node, &source),
                })
                .collect(),
        })
        .collect();

    Ok(FileAnalysis { summary, rows })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::row;

    #[test]
    fn value_finds_a_metric_by_name() {
        let row = row("f", &[("Cognitive", 4), ("Lines", 12)]);
        assert_eq!(row.value("Lines"), Some(12));
        assert_eq!(row.value("Nope"), None);
    }

    #[test]
    fn analyzes_a_rust_file() {
        let analysis = analyze_file(Path::new("samples/hello.rs")).unwrap();
        assert_eq!(analysis.summary.functions, 2);

        let names: Vec<&str> = analysis.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["classify", "add"]);
    }

    #[test]
    fn unsupported_files_are_an_error() {
        assert!(analyze_file(Path::new("samples/notes.txt")).is_err());
    }
}
