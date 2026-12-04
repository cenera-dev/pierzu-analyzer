//! `pierzu.toml`: per-metric thresholds, `enabled`, `allow_in`, assertion macros, `ignore` paths, and C++ macros to
//! ignore.

use pierzu_core::{Finding, Metric, Registry, Thresholds};
use pierzu_lang::{IgnoredMacros, ParseSettings, PathPatterns, check_macro_name};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;

const FILE_NAME: &str = "pierzu.toml";

#[derive(Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    #[serde(default)]
    ignore: Vec<String>,
    #[serde(default)]
    cpp: CppSection,
    #[serde(default)]
    metrics: BTreeMap<String, MetricSection>,
}

#[derive(Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields)]
struct CppSection {
    #[serde(default)]
    ignored_macros: Vec<String>,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct MetricSection {
    warn: Option<f64>,
    error: Option<f64>,
    enabled: Option<bool>,
    #[serde(default)]
    allow_in: Vec<String>,
    assertion_macros: Option<Vec<String>>,
}

/// A loaded configuration; it names only known metrics. Path patterns are relative to the folder
/// holding the file.
#[derive(Debug, Default)]
pub struct Config {
    pub ignore: PathPatterns,
    pub parsing: ParseSettings,
    metrics: BTreeMap<String, MetricSettings>,
}

#[derive(Debug)]
struct MetricSettings {
    enabled: bool,
    thresholds: Option<Thresholds>,
    allow_in: PathPatterns,
    assertion_macros: Option<Vec<String>>,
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
                .ok_or_else(|| unknown_metric(&id, metrics))?;
            let default = metric.default_config();
            let thresholds = thresholds(&id, default.thresholds, &section)?;
            let allow_in = PathPatterns::new(dir, &section.allow_in)?;
            let enabled = section.enabled.unwrap_or(true);
            let reads_assertions = default.assertion_macros.is_some();
            let assertion_macros =
                assertion_macros(&id, reads_assertions, section.assertion_macros)?;
            settings.insert(
                id,
                MetricSettings {
                    enabled,
                    thresholds,
                    allow_in,
                    assertion_macros,
                },
            );
        }
        let ignored_macros = IgnoredMacros::new(file.cpp.ignored_macros)
            .map_err(|error| format!("`ignored_macros` in [cpp]: {error}"))?;
        Ok(Self {
            ignore: PathPatterns::new(dir, &file.ignore)?,
            parsing: ParseSettings {
                ignored_macros,
                ..ParseSettings::default()
            },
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
                if settings.assertion_macros.is_some() {
                    config
                        .assertion_macros
                        .clone_from(&settings.assertion_macros);
                }
            }
            registry.register_with(metric, config);
        }
        registry
    }

    /// The metrics that `enabled = false` switches off.
    pub fn switched_off(&self) -> Vec<String> {
        let off = self
            .metrics
            .iter()
            .filter(|(_, settings)| !settings.enabled);
        off.map(|(id, _)| id.clone()).collect()
    }

    /// The metrics whose findings `allow_in` leaves out in some files.
    pub fn allowed_in_some_files(&self) -> Vec<String> {
        let allowed = self
            .metrics
            .iter()
            .filter(|(_, settings)| settings.enabled && !settings.allow_in.is_empty());
        allowed.map(|(id, _)| id.clone()).collect()
    }

    /// The names that `assertion_macros` adds for `metric`.
    pub fn assertion_macros(&self, metric: &str) -> &[String] {
        let settings = self.metrics.get(metric);
        let names = settings.and_then(|settings| settings.assertion_macros.as_deref());
        names.unwrap_or_default()
    }

    /// False for a finding in a file its metric's `allow_in` lists. Finding paths are relative to the repository
    /// root (the project root outside one), the folder this configuration is read from.
    pub fn reports(&self, finding: &Finding) -> bool {
        self.metrics
            .get(finding.metric())
            .is_none_or(|settings| !settings.allow_in.matches(finding.file().as_str()))
    }
}

/// Whether two texts of `pierzu.toml` set the same. A setting written with its default value differs from no setting. A
/// text that does not parse is compared as text, line ends aside.
pub fn same_settings(first: &str, second: &str) -> bool {
    let text = |file: &str| file.replace("\r\n", "\n");
    let parse = |file| toml::from_str::<ConfigFile>(file).ok();
    text(first) == text(second) || parse(first).is_some_and(|parsed| parse(second) == Some(parsed))
}

fn unknown_metric(id: &str, metrics: &[Box<dyn Metric>]) -> String {
    let mut known: Vec<&str> = metrics.iter().map(|metric| metric.id()).collect();
    known.sort_unstable();
    format!(
        "unknown metric {id:?} in [metrics.{id}]; the metrics you can configure are {}",
        known.join(", ")
    )
}

fn assertion_macros(
    id: &str,
    reads_assertions: bool,
    names: Option<Vec<String>>,
) -> Result<Option<Vec<String>>, String> {
    let Some(names) = names else {
        return Ok(None);
    };
    if !reads_assertions {
        return Err(format!(
            "{id} reads no assertions: remove `assertion_macros`"
        ));
    }
    for name in &names {
        check_macro_name(name)
            .map_err(|error| format!("`assertion_macros` in [metrics.{id}]: {error}"))?;
    }
    Ok(Some(names))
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
        reads_assertions: bool,
    }

    impl Metric for Fake {
        fn hint(&self) -> &'static str {
            ""
        }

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
                assertion_macros: self.reads_assertions.then(Vec::new),
            }
        }
        fn run(&self, _ctx: &Ctx) -> Vec<Finding> {
            Vec::new()
        }
    }

    fn metrics() -> Vec<Box<dyn Metric>> {
        vec![
            Box::new(Fake {
                id: "cyclomatic_complexity",
                thresholds: Some(Thresholds {
                    warn: 10.0,
                    error: 20.0,
                }),
                reads_assertions: false,
            }),
            Box::new(Fake {
                id: "panicking_shortcuts",
                thresholds: None,
                reads_assertions: false,
            }),
            Box::new(Fake {
                id: "tests_without_assertions",
                thresholds: None,
                reads_assertions: true,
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
    fn settings_are_the_same_whatever_the_comments_spaces_and_order() {
        let text = "[metrics.a]\nwarn = 5\n\n[metrics.b]\nenabled = false\n";
        let same = "# ours\n[metrics.b]\nenabled=false\n[metrics.a]\nwarn = 5.0 # agreed\n";
        assert!(same_settings(text, same));
        assert!(!same_settings(
            text,
            "[metrics.a]\nwarn = 6\n\n[metrics.b]\nenabled = false\n"
        ));
        assert!(!same_settings(text, "[metrics.a]\nwarn = 5\n"));
        assert!(
            !same_settings("", "[metrics.a]\n"),
            "a section is a setting"
        );
        assert!(same_settings("not valid\r\n", "not valid\n"), "as text");
        assert!(!same_settings("not valid", "not  valid"), "as text");
    }

    #[test]
    fn an_empty_file_keeps_every_default() {
        let config = parse("").unwrap();
        assert_eq!(
            thresholds_of(&config, "cyclomatic_complexity"),
            Some((10.0, 20.0))
        );
        assert!(
            config
                .registry(metrics())
                .config("panicking_shortcuts")
                .is_some()
        );
        assert!(!config.ignore.matches("src/a.rs"));
    }

    #[test]
    fn thresholds_override_the_defaults_one_by_one() {
        let config = parse("[metrics.cyclomatic_complexity]\nwarn = 12\n").unwrap();
        assert_eq!(
            thresholds_of(&config, "cyclomatic_complexity"),
            Some((12.0, 20.0))
        );
        let config = parse("[metrics.cyclomatic_complexity]\nwarn = 5\nerror = 8.5\n").unwrap();
        assert_eq!(
            thresholds_of(&config, "cyclomatic_complexity"),
            Some((5.0, 8.5))
        );
    }

    #[test]
    fn a_disabled_metric_is_not_registered() {
        let config = parse("[metrics.panicking_shortcuts]\nenabled = false\n").unwrap();
        let registry = config.registry(metrics());
        assert!(registry.config("panicking_shortcuts").is_none());
        assert!(registry.config("cyclomatic_complexity").is_some());
    }

    #[test]
    fn allow_in_drops_the_metric_s_findings_in_those_files() {
        let config =
            parse("[metrics.panicking_shortcuts]\nallow_in = [\"src/main.rs\", \"build.rs\"]\n")
                .unwrap();
        assert!(!config.reports(&finding("panicking_shortcuts", "src/main.rs")));
        assert!(!config.reports(&finding("panicking_shortcuts", "tools/build.rs")));
        assert!(config.reports(&finding("panicking_shortcuts", "src/lib.rs")));
        assert!(config.reports(&finding("cyclomatic_complexity", "src/main.rs")));
    }

    #[test]
    fn ignore_lists_paths_relative_to_the_file() {
        let config = parse("ignore = [\"fixtures/\", \"*.gen.rs\"]\n").unwrap();
        assert!(config.ignore.matches("fixtures/cyclomatic_complexity/a.rs"));
        assert!(config.ignore.matches("src/x.gen.rs"));
        assert!(!config.ignore.matches("src/x.rs"));
    }

    #[test]
    fn unknown_metric_ids_are_errors() {
        let error = parse("[metrics.no_such_metric]\nwarn = 1\n").unwrap_err();
        assert_eq!(
            error,
            "unknown metric \"no_such_metric\" in [metrics.no_such_metric]; \
             the metrics you can configure are cyclomatic_complexity, panicking_shortcuts, tests_without_assertions"
        );
    }

    #[test]
    fn unknown_keys_and_bad_toml_are_errors() {
        assert!(parse("ignore = [\"a\"\n").is_err());
        assert!(parse("ignored = []\n").is_err());
        assert!(parse("[metrics.cyclomatic_complexity]\nwarning = 3\n").is_err());
        assert!(parse("[metrics.cyclomatic_complexity]\nwarn = \"high\"\n").is_err());
    }

    #[test]
    fn ignored_macros_must_be_names_in_the_cpp_section() {
        assert!(parse("[cpp]\n").is_ok());
        assert!(parse("[cpp]\nignored_macros = []\n").is_ok());
        assert!(parse("[cpp]\nignored_macros = [\"API\", \"API\", \"_x9\"]\n").is_ok());
        let error = parse("[cpp]\nignored_macros = [\"API\", \"MY-API\"]\n").unwrap_err();
        assert_eq!(
            error,
            "`ignored_macros` in [cpp]: \"MY-API\" is not a macro name: use only the letters A-Z and a-z, digits \
             and `_`, and do not start with a digit"
        );
        let error = parse("[cpp]\nignored_macros = [\"class\"]\n").unwrap_err();
        assert_eq!(
            error,
            "`ignored_macros` in [cpp]: \"class\" is a C++ keyword, not a macro name"
        );
        assert!(parse("[cpp]\nignored_macro = [\"API\"]\n").is_err());
        assert!(parse("[cpp]\nignored_macros = \"API\"\n").is_err());
        assert!(parse("ignored_macros = [\"API\"]\n").is_err());
        assert!(parse("[rust]\nignored_macros = [\"API\"]\n").is_err());
    }

    #[test]
    fn thresholds_must_make_sense_for_the_metric() {
        let error = parse("[metrics.panicking_shortcuts]\nwarn = 1\n").unwrap_err();
        assert!(
            error.contains("panicking_shortcuts has no thresholds"),
            "{error}"
        );
        let error = parse("[metrics.cyclomatic_complexity]\nerror = 5\n").unwrap_err();
        assert!(
            error.contains("the default `warn` (10) is above the `error` (5)"),
            "{error}"
        );
        for bad in ["nan", "inf", "-1"] {
            let error =
                parse(&format!("[metrics.cyclomatic_complexity]\nwarn = {bad}\n")).unwrap_err();
            assert!(
                error.contains("`warn` must be a number of 0 or more"),
                "{error}"
            );
        }
    }

    #[test]
    fn assertion_macros_are_names_for_a_metric_that_reads_assertions() {
        let assertions_of = |text: &str| {
            let registry = parse(text).unwrap().registry(metrics());
            registry
                .config("tests_without_assertions")
                .and_then(|config| config.assertion_macros.clone())
        };
        assert_eq!(assertions_of(""), Some(Vec::new()));
        let section = "[metrics.tests_without_assertions]\nassertion_macros = ";
        assert_eq!(
            assertions_of(&format!("{section}[\"MY_CHECK\", \"verify\"]\n")),
            Some(vec!["MY_CHECK".to_owned(), "verify".to_owned()])
        );
        let error = parse(&format!("{section}[\"MY-CHECK\"]\n")).unwrap_err();
        assert!(
            error.starts_with(
                "`assertion_macros` in [metrics.tests_without_assertions]: \"MY-CHECK\" is not a macro name"
            ),
            "{error}"
        );
        let error = parse("[metrics.panicking_shortcuts]\nassertion_macros = [\"MY_CHECK\"]\n")
            .unwrap_err();
        assert_eq!(
            error,
            "panicking_shortcuts reads no assertions: remove `assertion_macros`"
        );
    }

    #[test]
    fn a_missing_file_means_defaults() {
        let dir = std::env::temp_dir().join("pierzu-config-missing-dir");
        let config = Config::load(&dir, &metrics()).unwrap();
        assert_eq!(
            thresholds_of(&config, "cyclomatic_complexity"),
            Some((10.0, 20.0))
        );
    }
}
