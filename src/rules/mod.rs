pub mod complex_method;

use crate::analysis::FunctionRow;
use std::path::PathBuf;

pub struct Finding {
    pub rule: &'static str,
    pub file: PathBuf,
    pub function: String,
    pub line: usize,
    pub message: String,
}

pub trait Rule {
    fn name(&self) -> &'static str;
    fn check(&self, row: &FunctionRow) -> Option<Finding>;
}
