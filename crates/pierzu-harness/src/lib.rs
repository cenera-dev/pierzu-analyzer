//! Checks Pierzu itself: on its fixtures and on real projects.
//!
//! Runs a metric on its fixtures (`fixtures/<metric>/`) and compares the findings with `expected.json`.

pub mod corpus;
pub mod evaluation;
pub mod fuzz;
mod pierzu_run;
pub mod time_budget;

use pierzu_core::{Finding, Metric, Registry, run_metrics};
use pierzu_lang::{IgnoredMacros, ParseSettings, PathPatterns, language_for_path};
use serde::Deserialize;
use std::fmt;
use std::io::ErrorKind;
use std::path::Path;

/// One finding as `expected.json` lists it. Message and fingerprint are not compared.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expected {
    /// Relative to the fixture folder, with `/`.
    pub file: String,
    pub unit: String,
    pub line: usize,
    pub value: f64,
    pub severity: String,
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{} {} value {} {}",
            self.file, self.line, self.unit, self.value, self.severity
        )
    }
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub missing: Vec<Expected>,
    pub unexpected: Vec<Expected>,
}

impl Outcome {
    pub fn passed(&self) -> bool {
        self.missing.is_empty() && self.unexpected.is_empty()
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for finding in &self.missing {
            writeln!(f, "  missing:    {finding}")?;
        }
        for finding in &self.unexpected {
            writeln!(f, "  unexpected: {finding}")?;
        }
        Ok(())
    }
}

/// The languages whose fixtures are checked.
pub const CHECKED_LANGUAGES: &[&str] = &["rust", "cpp"];

/// Runs `metric` on the fixture files in `dir` written in one of `languages` (language names, e.g. `"rust"`)
/// and compares its findings with the matching entries of `dir/expected.json`. `dir/ignored_macros.json`, when
/// there is one, lists the C++ macros to ignore.
///
/// Errors when the fixtures can't be read, a checked fixture file is not read in full (fixtures must parse
/// cleanly), or an expected entry names a file of no supported language.
pub fn check_fixture(
    metric: Box<dyn Metric>,
    dir: &Path,
    languages: &[&str],
) -> Result<Outcome, String> {
    let wanted = expected_findings(dir, languages)?;
    let loaded = pierzu_lang::load(dir, &PathPatterns::default(), &parse_settings(dir)?)
        .map_err(|error| error.to_string())?;
    let skipped = loaded.skipped();
    if !skipped.is_empty() {
        return Err(skipped.join("\n"));
    }
    let files: Vec<_> = loaded
        .files
        .into_iter()
        .filter(|file| languages.contains(&file.parsed().language()))
        .collect();
    let broken: Vec<_> = files
        .iter()
        .filter(|file| !file.parsed().is_fully_read())
        .map(|file| file.path().to_string())
        .collect();
    if !broken.is_empty() {
        return Err(format!(
            "fixtures must be read in full, without parse errors or preprocessor lines joined with the code below: {}",
            broken.join(", ")
        ));
    }

    let mut registry = Registry::new();
    registry.register(metric);
    let fixture_dir = loaded.root_in_project;
    let actual = run_metrics(&registry, &files)
        .iter()
        .map(|finding| as_expected(finding, &fixture_dir))
        .collect();
    Ok(compare(wanted, actual))
}

fn parse_settings(dir: &Path) -> Result<ParseSettings, String> {
    let path = dir.join("ignored_macros.json");
    let at_path = |error: &dyn fmt::Display| format!("{}: {error}", path.display());
    let names: Vec<String> = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|error| at_path(&error))?,
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(at_path(&error)),
    };
    let ignored_macros = IgnoredMacros::new(names).map_err(|error| at_path(&error))?;
    Ok(ParseSettings {
        ignored_macros,
        ..ParseSettings::default()
    })
}

/// The entries of `dir/expected.json` for files in one of `languages`.
fn expected_findings(dir: &Path, languages: &[&str]) -> Result<Vec<Expected>, String> {
    let path = dir.join("expected.json");
    let at_path = |error: &dyn fmt::Display| format!("{}: {error}", path.display());
    let text = std::fs::read_to_string(&path).map_err(|error| at_path(&error))?;
    let expected: Vec<Expected> = serde_json::from_str(&text).map_err(|error| at_path(&error))?;
    let mut wanted = Vec::new();
    for entry in expected {
        let Some(language) = language_for_path(Path::new(&entry.file)) else {
            return Err(at_path(&format!("{}: no supported language", entry.file)));
        };
        if languages.contains(&language.name()) {
            wanted.push(entry);
        }
    }
    Ok(wanted)
}

/// `fixture_dir` is the fixture folder's path from the repository root, which `expected.json` leaves out.
fn as_expected(finding: &Finding, fixture_dir: &Path) -> Expected {
    let file = Path::new(finding.file().as_str());
    Expected {
        file: file
            .strip_prefix(fixture_dir)
            .unwrap_or(file)
            .to_string_lossy()
            .into_owned(),
        unit: finding.unit().to_owned(),
        line: finding.line(),
        value: finding.value(),
        severity: finding.severity().as_str().to_owned(),
    }
}

fn compare(mut missing: Vec<Expected>, actual: Vec<Expected>) -> Outcome {
    let mut unexpected = Vec::new();
    for finding in actual {
        match missing.iter().position(|wanted| *wanted == finding) {
            Some(index) => {
                missing.remove(index);
            }
            None => unexpected.push(finding),
        }
    }
    Outcome {
        missing,
        unexpected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(unit: &str, value: f64) -> Expected {
        Expected {
            file: "positive/a.rs".to_owned(),
            unit: unit.to_owned(),
            line: 3,
            value,
            severity: "Warning".to_owned(),
        }
    }

    #[test]
    fn reports_missing_and_unexpected_findings() {
        let outcome = compare(
            vec![entry("a::f", 10.0), entry("a::g", 12.0)],
            vec![entry("a::f", 10.0), entry("a::g", 13.0)],
        );
        assert!(!outcome.passed());
        assert_eq!(outcome.missing, [entry("a::g", 12.0)]);
        assert_eq!(outcome.unexpected, [entry("a::g", 13.0)]);
    }

    #[test]
    fn duplicates_must_match_one_to_one() {
        let outcome = compare(vec![entry("a::f", 10.0)], vec![entry("a::f", 10.0); 2]);
        assert_eq!(outcome.unexpected.len(), 1);
        assert!(compare(vec![entry("a::f", 10.0)], vec![entry("a::f", 10.0)]).passed());
    }
}
