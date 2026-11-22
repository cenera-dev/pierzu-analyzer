//! Hand-built results for unit tests, so rules and scores are tested without parsing C.

use crate::analysis::{FileSummary, FunctionRow, MetricValue};
use crate::metrics::lines::LineCounts;
use std::path::PathBuf;

/// A function `name` in `a.c`, line 3, with these `(metric name, value)` pairs.
pub fn row(name: &str, metrics: &[(&'static str, usize)]) -> FunctionRow {
    FunctionRow {
        file: PathBuf::from("a.c"),
        name: name.to_string(),
        line: 3,
        metrics: metrics
            .iter()
            .map(|&(name, value)| MetricValue { name, value })
            .collect(),
    }
}

/// `a.c` with `code` code lines and `functions` functions; the other counts are 0.
pub fn summary(code: usize, functions: usize) -> FileSummary {
    FileSummary {
        path: PathBuf::from("a.c"),
        lines: LineCounts {
            total: code,
            blank: 0,
            comment: 0,
            code,
            bytes: 0,
        },
        functions,
    }
}
