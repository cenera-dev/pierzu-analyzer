//! Diff size: how big a change is, in changed lines and in changed files. Never ratcheted: it judges each
//! change on its own.

use crate::threshold::{self, Measured};
use pierzu_core::{
    Ctx, Diff, Finding, Location, Metric, MetricConfig, RepoPath, Scope, Thresholds,
};

/// Lines added plus lines deleted (CH-01.lines).
pub struct DiffLines;

/// CH-01.files.
pub struct DiffFiles;

/// What diff findings name as their unit and file: the change, not a place in the code.
const THE_CHANGE: &str = "<diff>";

impl Metric for DiffLines {
    fn id(&self) -> &'static str {
        "CH-01.lines"
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerDiff
    }

    fn default_config(&self) -> MetricConfig {
        thresholds(400.0, 1000.0)
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        measure(self, ctx, "lines changed", Diff::changed_lines)
    }
}

impl Metric for DiffFiles {
    fn id(&self) -> &'static str {
        "CH-01.files"
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerDiff
    }

    fn default_config(&self) -> MetricConfig {
        thresholds(15.0, 40.0)
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        measure(self, ctx, "files changed", |diff| diff.files.len())
    }
}

fn thresholds(warn: f64, error: f64) -> MetricConfig {
    MetricConfig {
        thresholds: Some(Thresholds { warn, error }),
    }
}

fn measure(
    metric: &dyn Metric,
    ctx: &Ctx,
    what: &str,
    size: impl Fn(&Diff) -> usize,
) -> Vec<Finding> {
    let (Some(diff), Ok(file)) = (ctx.diff, RepoPath::new(THE_CHANGE)) else {
        return Vec::new();
    };
    let location = Location {
        unit: THE_CHANGE.to_owned(),
        file,
        line: 1,
    };
    threshold::finding(metric, ctx, Measured::new(location, what, size(diff)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pierzu_core::{DiffFile, Registry, Severity, run_diff_metrics};

    fn diff(files: usize, lines_each: usize) -> Diff {
        Diff {
            files: (0..files)
                .map(|index| DiffFile {
                    path: format!("src/f{index}.rs"),
                    added: lines_each,
                    deleted: 0,
                })
                .collect(),
        }
    }

    fn findings(diff: &Diff) -> Vec<(&'static str, f64, Severity)> {
        let mut registry = Registry::new();
        registry.register(Box::new(DiffLines));
        registry.register(Box::new(DiffFiles));
        run_diff_metrics(&registry, diff)
            .iter()
            .map(|finding| (finding.metric(), finding.value(), finding.severity()))
            .collect()
    }

    #[test]
    fn a_small_change_has_no_finding() {
        assert!(findings(&diff(14, 28)).is_empty());
        assert!(findings(&Diff::default()).is_empty());
    }

    #[test]
    fn counts_added_and_deleted_lines() {
        let one = Diff {
            files: vec![DiffFile {
                path: "src/a.rs".to_owned(),
                added: 250,
                deleted: 150,
            }],
        };
        assert_eq!(findings(&one), [("CH-01.lines", 400.0, Severity::Warning)]);
    }

    #[test]
    fn thresholds_are_inclusive() {
        assert_eq!(
            findings(&diff(15, 66)),
            [
                ("CH-01.files", 15.0, Severity::Warning),
                ("CH-01.lines", 990.0, Severity::Warning)
            ]
        );
        assert_eq!(
            findings(&diff(40, 25)),
            [
                ("CH-01.files", 40.0, Severity::Error),
                ("CH-01.lines", 1000.0, Severity::Error)
            ]
        );
    }

    #[test]
    fn findings_name_the_change() {
        let mut registry = Registry::new();
        registry.register(Box::new(DiffFiles));
        let found = run_diff_metrics(&registry, &diff(20, 1));
        assert_eq!(found[0].unit(), "<diff>");
        assert_eq!(found[0].file().as_str(), "<diff>");
        assert_eq!(found[0].line(), 1);
        assert_eq!(found[0].message(), "files changed 20 (threshold 15)");
    }
}
