//! What every command does first: load the configuration, analyze the files under a path, apply suppressions.

use crate::config::Config;
use pierzu_core::{
    AnalyzedFile, BUILT_IN_METRICS, Diff, Finding, MetricIds, PARSE_ERROR, Registry, RepoPath,
    apply_suppressions, run_diff_metrics, run_metrics,
};
use pierzu_lang::Loaded;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Analyzed {
    /// The repository root (outside a repository, the analyzed folder): where `pierzu.toml` and the baseline are.
    pub project_root: PathBuf,
    pub loaded: Loaded,
    /// In the engine's order, after suppressions and `allow_in`.
    pub findings: Vec<Finding>,
    /// The findings inline suppressions removed.
    pub suppressed: Vec<Finding>,
    /// Every metric Pierzu has (enabled or not) and the built-in findings, with their versions.
    pub metric_versions: BTreeMap<String, u32>,
    config: Config,
    registry: Registry,
    metric_ids: MetricIds,
    /// Files with code the parser could not read, whose units holding it were not measured.
    unparsed: BTreeSet<String>,
}

/// Unreadable files are printed as warnings on stderr. Finding no file to analyze is an error, so a wrong path
/// can't pass a CI gate.
pub fn analyze(path: &Path) -> Result<Analyzed, String> {
    let analyzed = analyze_any(path)?;
    for error in &analyzed.loaded.errors {
        eprintln!("pierzu: warning: {error}");
    }
    if analyzed.loaded.files.is_empty() {
        return Err(format!(
            "{}: no Rust or C++ files to analyze",
            path.display()
        ));
    }
    Ok(analyzed)
}

/// [`analyze`], where finding no file is a valid answer (a folder a pull request adds had none at its base),
/// leaving the unreadable files (`loaded.errors`) for the caller to report.
pub fn analyze_any(path: &Path) -> Result<Analyzed, String> {
    let project_root = pierzu_lang::project_root(path);
    let metrics = pierzu_metrics::all();
    let config = Config::load(&project_root, &metrics)?;
    let loaded =
        pierzu_lang::load_ignoring(path, &config.ignore).map_err(|error| error.to_string())?;
    let mut metric_versions: BTreeMap<String, u32> = metrics
        .iter()
        .map(|metric| (metric.id().to_owned(), metric.version()))
        .collect();
    metric_versions.extend(BUILT_IN_METRICS.map(|(id, version)| (id.to_owned(), version)));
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
    let unparsed = findings
        .iter()
        .filter(|finding| finding.metric() == PARSE_ERROR)
        .map(|finding| finding.file().as_str().to_owned())
        .collect();
    Ok(Analyzed {
        project_root,
        loaded,
        findings,
        suppressed: suppressions.suppressed,
        metric_versions,
        config,
        registry,
        metric_ids,
        unparsed,
    })
}

impl Analyzed {
    /// The findings of the enabled diff metrics on `diff`.
    pub fn diff_findings(&self, diff: &Diff) -> Vec<Finding> {
        run_diff_metrics(&self.registry, diff)
    }

    /// Whether `pierzu.toml` leaves `path` (relative to the project root) out of the analysis.
    pub fn ignores(&self, path: &str) -> bool {
        self.config.ignore.matches(path)
    }

    /// Files with code the parser could not read.
    pub fn unparsed(&self) -> &BTreeSet<String> {
        &self.unparsed
    }

    /// Whether this run would have found the findings of `metric` in `file`: the file is under the analyzed
    /// path, could be read and fully parsed (or is gone, or skipped on purpose), the metric ran, and `allow_in`
    /// doesn't hide it there.
    pub fn observes(&self, metric: &str, file: &str) -> bool {
        self.contains_file(file)
            && !self
                .loaded
                .unreadable
                .iter()
                .any(|path| path.as_str() == file)
            && !self.unparsed.contains(file)
            && self.metric_ids.is_enabled(metric)
            && self.config.reports_in(metric, file)
    }

    pub fn loaded_file(&self, file: &str) -> bool {
        RepoPath::new(file)
            .is_ok_and(|path| AnalyzedFile::position(&self.loaded.files, &path).is_some())
    }

    /// Whether `file` (relative to the project root) is under the analyzed path.
    pub fn contains_file(&self, file: &str) -> bool {
        Path::new(file).starts_with(&self.loaded.root_in_project)
    }
}
