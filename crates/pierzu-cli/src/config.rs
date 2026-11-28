//! `pierzu.toml`: per-metric thresholds, `enabled`, `allow_in`, and `ignore` paths.

use pierzu_core::{Finding, Metric, Registry, Scope, Thresholds};
use pierzu_lang::PathPatterns;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

pub const FILE_NAME: &str = "pierzu.toml";

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    #[serde(default)]
    ignore: Vec<String>,
    #[serde(default)]
    metrics: BTreeMap<String, MetricSection>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MetricSection {
    warn: Option<f64>,
    error: Option<f64>,
    enabled: Option<bool>,
    #[serde(default)]
    allow_in: Vec<String>,
}

/// A loaded configuration; every metric ID in it is a known metric. Path patterns are relative to the folder
/// holding the file.
#[derive(Debug, Default)]
pub struct Config {
    pub ignore: PathPatterns,
    metrics: BTreeMap<String, MetricSettings>,
}

#[derive(Debug)]
struct MetricSettings {
    enabled: bool,
    thresholds: Option<Thresholds>,
    allow_in: PathPatterns,
}

impl Config {
    /// Reads `dir/pierzu.toml`; no file means the defaults.
    pub fn load(dir: &Path, metrics: &[Box<dyn Metric>]) -> Result<Self, String> {
        let path = dir.join(FILE_NAME);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text, dir, metrics)
                .map_err(|error| format!("{}: {error}", path.display())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }

    fn parse(text: &str, dir: &Path, metrics: &[Box<dyn Metric>]) -> Result<Self, String> {
        let file: ConfigFile = toml::from_str(text).map_err(|error| error.to_string())?;
        let mut settings = BTreeMap::new();
        for (id, section) in file.metrics {
            let metric = metrics
                .iter()
                .find(|metric| metric.id() == id)
                .ok_or_else(|| format!("unknown metric {id:?} in [metrics.{id}]"))?;
            let thresholds = thresholds(&id, metric.default_config().thresholds, &section)?;
            if metric.scope() == Scope::PerDiff && !section.allow_in.is_empty() {
                return Err(format!(
                    "{id} measures a change, not files: remove `allow_in`"
                ));
            }
            let allow_in = PathPatterns::new(dir, &section.allow_in)?;
            let enabled = section.enabled.unwrap_or(true);
            settings.insert(
                id,
                MetricSettings {
                    enabled,
                    thresholds,
                    allow_in,
                },
            );
        }
        Ok(Self {
            ignore: PathPatterns::new(dir, &file.ignore)?,
            metrics: settings,
        })
    }

    /// The enabled `metrics`, each with its thresholds from this configuration or its defaults.
    pub fn registry(&self, metrics: Vec<Box<dyn Metric>>) -> Registry {
        let mut registry = Registry::new();
        for metric in metrics {
            let mut config = metric.default_config();
            if let Some(settings) = self.metrics.get(metric.id()) {
                if !settings.enabled {
                    continue;
                }
                config.thresholds = settings.thresholds;
            }
            registry.register_with(metric, config);
        }
        registry
    }

    /// False for a finding in a file its metric's `allow_in` lists. Finding paths are relative to the repository
    /// root (the project root outside one), the folder this configuration is read from.
    pub fn reports(&self, finding: &Finding) -> bool {
        self.reports_in(finding.metric(), finding.file().as_str())
    }

    /// [`reports`](Self::reports) for the findings of `metric` in `file`.
    pub fn reports_in(&self, metric: &str, file: &str) -> bool {
        self.metrics
            .get(metric)
            .is_none_or(|settings| !settings.allow_in.matches(file))
    }
}

fn thresholds(
    id: &str,
    default: Option<Thresholds>,
    section: &MetricSection,
) -> Result<Option<Thresholds>, String> {
    let Some(default) = default else {
        return match (section.warn, section.error) {
            (None, None) => Ok(None),
            _ => Err(format!("{id} has no thresholds: remove `warn` and `error`")),
        };
    };
    for (key, value) in [("warn", section.warn), ("error", section.error)] {
        if value.is_some_and(|value| !value.is_finite() || value < 0.0) {
            return Err(format!("{id}: `{key}` must be a number of 0 or more"));
        }
    }
    let thresholds = Thresholds {
        warn: section.warn.unwrap_or(default.warn),
        error: section.error.unwrap_or(default.error),
    };
    if thresholds.warn > thresholds.error {
        let origin = |set: Option<f64>| if set.is_some() { "" } else { "default " };
        return Err(format!(
            "{id}: the {}`warn` ({}) is above the {}`error` ({}); set both",
            origin(section.warn),
            thresholds.warn,
            origin(section.error),
            thresholds.error
        ));
    }
    Ok(Some(thresholds))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pierzu_core::{Ctx, FindingBasics, Location, MetricConfig, RepoPath, Scope, Severity};

    struct Fake {
        id: &'static str,
        thresholds: Option<Thresholds>,
    }

    impl Metric for Fake {
        fn id(&self) -> &'static str {
            self.id
        }
        fn version(&self) -> u32 {
            1
        }
        fn scope(&self) -> Scope {
            Scope::PerUnit
        }
        fn default_config(&self) -> MetricConfig {
            MetricConfig {
                thresholds: self.thresholds,
            }
        }
        fn run(&self, _ctx: &Ctx) -> Vec<Finding> {
            Vec::new()
        }
    }

    fn metrics() -> Vec<Box<dyn Metric>> {
        vec![
            Box::new(Fake {
                id: "CX-01",
                thresholds: Some(Thresholds {
                    warn: 10.0,
                    error: 20.0,
                }),
            }),
            Box::new(Fake {
                id: "ER-02",
                thresholds: None,
            }),
        ]
    }

    fn parse(text: &str) -> Result<Config, String> {
        Config::parse(text, Path::new("repo"), &metrics())
    }

    fn thresholds_of(config: &Config, id: &str) -> Option<(f64, f64)> {
        let registry = config.registry(metrics());
        registry
            .config(id)
            .and_then(|config| config.thresholds)
            .map(|t| (t.warn, t.error))
    }

    fn finding(metric: &'static str, file: &str) -> Finding {
        let location = Location {
            unit: "crate::f".to_owned(),
            file: RepoPath::new(file).unwrap(),
            line: 1,
        };
        Finding::measured(
            FindingBasics {
                metric,
                metric_version: 1,
                location,
                severity: Severity::Warning,
                message: String::new(),
            },
            "",
            1.0,
            None,
        )
    }

    #[test]
    fn an_empty_file_keeps_every_default() {
        let config = parse("").unwrap();
        assert_eq!(thresholds_of(&config, "CX-01"), Some((10.0, 20.0)));
        assert!(config.registry(metrics()).config("ER-02").is_some());
        assert!(!config.ignore.matches("src/a.rs"));
    }

    #[test]
    fn thresholds_override_the_defaults_one_by_one() {
        let config = parse("[metrics.CX-01]\nwarn = 12\n").unwrap();
        assert_eq!(thresholds_of(&config, "CX-01"), Some((12.0, 20.0)));
        let config = parse("[metrics.CX-01]\nwarn = 5\nerror = 8.5\n").unwrap();
        assert_eq!(thresholds_of(&config, "CX-01"), Some((5.0, 8.5)));
    }

    #[test]
    fn a_disabled_metric_is_not_registered() {
        let config = parse("[metrics.ER-02]\nenabled = false\n").unwrap();
        let registry = config.registry(metrics());
        assert!(registry.config("ER-02").is_none());
        assert!(registry.config("CX-01").is_some());
    }

    #[test]
    fn allow_in_drops_the_metric_s_findings_in_those_files() {
        let config =
            parse("[metrics.ER-02]\nallow_in = [\"src/main.rs\", \"build.rs\"]\n").unwrap();
        assert!(!config.reports(&finding("ER-02", "src/main.rs")));
        assert!(!config.reports(&finding("ER-02", "tools/build.rs")));
        assert!(config.reports(&finding("ER-02", "src/lib.rs")));
        assert!(config.reports(&finding("CX-01", "src/main.rs")));
    }

    #[test]
    fn ignore_lists_paths_relative_to_the_file() {
        let config = parse("ignore = [\"fixtures/\", \"*.gen.rs\"]\n").unwrap();
        assert!(config.ignore.matches("fixtures/CX-01/a.rs"));
        assert!(config.ignore.matches("src/x.gen.rs"));
        assert!(!config.ignore.matches("src/x.rs"));
    }

    #[test]
    fn unknown_metric_ids_are_errors() {
        let error = parse("[metrics.CX-99]\nwarn = 1\n").unwrap_err();
        assert!(error.contains("unknown metric \"CX-99\""), "{error}");
    }

    #[test]
    fn unknown_keys_and_bad_toml_are_errors() {
        assert!(parse("ignore = [\"a\"\n").is_err());
        assert!(parse("ignored = []\n").is_err());
        assert!(parse("[metrics.CX-01]\nwarning = 3\n").is_err());
        assert!(parse("[metrics.CX-01]\nwarn = \"high\"\n").is_err());
    }

    #[test]
    fn thresholds_must_make_sense_for_the_metric() {
        let error = parse("[metrics.ER-02]\nwarn = 1\n").unwrap_err();
        assert!(error.contains("ER-02 has no thresholds"), "{error}");
        let error = parse("[metrics.CX-01]\nerror = 5\n").unwrap_err();
        assert!(
            error.contains("the default `warn` (10) is above the `error` (5)"),
            "{error}"
        );
        for bad in ["nan", "inf", "-1"] {
            let error = parse(&format!("[metrics.CX-01]\nwarn = {bad}\n")).unwrap_err();
            assert!(
                error.contains("`warn` must be a number of 0 or more"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_missing_file_means_defaults() {
        let dir = std::env::temp_dir().join("pierzu-config-missing-dir");
        let config = Config::load(&dir, &metrics()).unwrap();
        assert_eq!(thresholds_of(&config, "CX-01"), Some((10.0, 20.0)));
    }
}
