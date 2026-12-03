//! Load the configuration, analyze the files under a path, apply suppressions.

use crate::tell;
use pierzu_config::Config;
use pierzu_core::{AnalyzedFile, Finding, MetricIds, apply_suppressions, run_metrics_with_base};
use pierzu_lang::{Loaded, ParseSettings};
use pierzu_metrics::Coverage;
use pierzu_report::{ConfigurationEffect, FileMeasured, Measured};
use std::path::Path;

pub struct Analyzed {
    pub loaded: Loaded,
    /// In the engine's order, after suppressions and `allow_in`.
    pub findings: Vec<Finding>,
    /// How many findings inline suppressions removed.
    pub suppressed: usize,
    pub measured: Measured,
    pub configuration: ConfigurationEffect,
}

/// Unreadable files are printed as warnings on stderr. Finding no file to analyze is an error, so a wrong path
/// can't look like a clean run.
pub fn analyze(path: &Path) -> Result<Analyzed, String> {
    let project_root = pierzu_lang::project_root(path);
    let config = Config::load(&project_root, &pierzu_metrics::all())?;
    let loaded = load_project(
        path,
        &config,
        &config.parsing.for_project(path, &config.ignore),
    )?;
    let analyzed = analyze_loaded(loaded, &config, None, |_| true);
    for skipped in analyzed.loaded.skipped() {
        tell(&format!("warning: {skipped}"));
    }
    if analyzed.loaded.files.is_empty() {
        let why = match analyzed.loaded.over_limit.is_empty() {
            true => "no Rust or C++ files to analyze",
            false => "no Rust or C++ files to analyze under the safety limits",
        };
        return Err(format!("{}: {why}", path.display()));
    }
    Ok(analyzed)
}

pub fn load_project(
    path: &Path,
    config: &Config,
    settings: &ParseSettings,
) -> Result<Loaded, String> {
    pierzu_lang::load(path, &config.ignore, settings).map_err(|error| error.to_string())
}

/// Only the files that `is_analyzed` accepts: the others are still found and parsed, so that the order of the files
/// and their names do not depend on it. With the files of a `base`, the analysis is that of a change to it.
pub fn analyze_loaded(
    mut loaded: Loaded,
    config: &Config,
    base: Option<&[AnalyzedFile]>,
    is_analyzed: impl Fn(&AnalyzedFile) -> bool,
) -> Analyzed {
    let metrics = pierzu_metrics::all();
    loaded.files.retain(is_analyzed);
    let known: Vec<&'static str> = metrics.iter().map(|metric| metric.id()).collect();
    let registry = config.registry(metrics);
    let metric_ids = MetricIds::new(known, registry.ids_checked_for_unused_suppressions());
    let mut findings = run_metrics_with_base(&registry, &loaded.files, base);
    // Before suppressing, so a finding `allow_in` hides is never counted as suppressed; after, so it also
    // applies to the suppression warnings.
    findings.retain(|finding| config.reports(finding));
    let suppressions = apply_suppressions(&loaded.files, findings, &metric_ids);
    let mut findings = suppressions.findings;
    findings.retain(|finding| config.reports(finding));
    Analyzed {
        measured: measured(&loaded.files, loaded.unread_lines),
        configuration: ConfigurationEffect {
            switched_off: config.switched_off(),
            allowed_in_some_files: config.allowed_in_some_files(),
            ignored: loaded.ignored,
        },
        loaded,
        findings,
        suppressed: suppressions.suppressed,
    }
}

fn measured(files: &[AnalyzedFile], unread_lines: usize) -> Measured {
    let per_file: Vec<(&AnalyzedFile, Coverage)> = files
        .iter()
        .map(|file| (file, Coverage::of(file)))
        .collect();
    let total: Coverage = per_file.iter().map(|(_, coverage)| *coverage).sum();
    let per_file = per_file.into_iter().map(|(file, coverage)| {
        let measured = FileMeasured {
            lines: coverage.lines,
            measured_lines: coverage.measured_lines,
        };
        (file.path().clone(), measured)
    });
    Measured {
        lines: total.lines + unread_lines,
        measured_lines: total.measured_lines,
        per_file: per_file.collect(),
    }
}
