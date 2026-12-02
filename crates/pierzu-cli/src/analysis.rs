//! Load the configuration, analyze the files under a path, apply suppressions.

use crate::tell;
use pierzu_config::Config;
use pierzu_core::{AnalyzedFile, Finding, MetricIds, apply_suppressions, run_metrics};
use pierzu_lang::Loaded;
use std::path::Path;

pub struct Analyzed {
    pub loaded: Loaded,
    /// In the engine's order, after suppressions and `allow_in`.
    pub findings: Vec<Finding>,
    /// How many findings inline suppressions removed.
    pub suppressed: usize,
}

/// Unreadable files are printed as warnings on stderr. Finding no file to analyze is an error, so a wrong path
/// can't look like a clean run.
pub fn analyze(path: &Path) -> Result<Analyzed, String> {
    let project_root = pierzu_lang::project_root(path);
    let config = Config::load(&project_root, &pierzu_metrics::all())?;
    let analyzed = analyze_project(path, &config, |_| true)?;
    for error in &analyzed.loaded.errors {
        tell(&format!("warning: {error}"));
    }
    if analyzed.loaded.files.is_empty() {
        return Err(format!(
            "{}: no Rust or C++ files to analyze",
            path.display()
        ));
    }
    Ok(analyzed)
}

/// Only the files that `is_analyzed` accepts: the others are still found and parsed, so that the order of the files
/// and their names do not depend on it.
pub fn analyze_project(
    path: &Path,
    config: &Config,
    is_analyzed: impl Fn(&AnalyzedFile) -> bool,
) -> Result<Analyzed, String> {
    let metrics = pierzu_metrics::all();
    let mut loaded = pierzu_lang::load(path, &config.ignore, &config.parsing)
        .map_err(|error| error.to_string())?;
    loaded.files.retain(is_analyzed);
    let known: Vec<&'static str> = metrics.iter().map(|metric| metric.id()).collect();
    let registry = config.registry(metrics);
    let metric_ids = MetricIds::new(known, registry.ids());
    let mut findings = run_metrics(&registry, &loaded.files);
    // Before suppressing, so a finding `allow_in` hides is never counted as suppressed; after, so it also
    // applies to the suppression warnings.
    findings.retain(|finding| config.reports(finding));
    let suppressions = apply_suppressions(&loaded.files, findings, &metric_ids);
    let mut findings = suppressions.findings;
    findings.retain(|finding| config.reports(finding));
    Ok(Analyzed {
        loaded,
        findings,
        suppressed: suppressions.suppressed,
    })
}
