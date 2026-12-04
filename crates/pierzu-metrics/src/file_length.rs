//! File length: the lines of code of a file outside its test code.

use crate::threshold::{self, Measured};
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Thresholds};
use pierzu_lang::production_lines_of_code;

pub struct FileLength;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 500.0,
    error: 1000.0,
};

impl Metric for FileLength {
    fn id(&self) -> &'static str {
        "file_length"
    }

    fn hint(&self) -> &'static str {
        "Move a group of related functions or types into its own file."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerFile
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
            ..MetricConfig::default()
        }
    }

    fn measures_around_errors(&self) -> bool {
        true
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some(file) = ctx.file else {
            return Vec::new();
        };
        let Some(unit) = file.file_unit() else {
            return Vec::new();
        };
        threshold::finding(
            self,
            ctx,
            Measured::new(
                file.location(unit),
                "file length",
                production_lines_of_code(file),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::fixture;

    #[test]
    fn files_below_the_threshold_have_their_exact_values() {
        for path in [
            "negative/file_length_below_warn.rs",
            "negative/file_length_below_warn.cpp",
        ] {
            let (_, file) = fixture("file_length", path);
            assert_eq!(production_lines_of_code(&file), 499, "{path}");
        }
    }
}
