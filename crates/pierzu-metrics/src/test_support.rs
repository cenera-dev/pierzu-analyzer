#![cfg(test)]

use pierzu_core::{AnalyzedFile, Finding, Metric, Registry, RepoPath, Unit, UnitKind, run_metrics};
use pierzu_lang::{Cpp, Language, Rust, language_for_path, parse_file, parse_source};
use std::path::Path;

/// `fixtures/<metric>/<fixture>` ready for the engine, with its language.
pub(crate) fn fixture(metric: &str, fixture: &str) -> (&'static dyn Language, AnalyzedFile) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(metric)
        .join(fixture);
    let language = language_for_path(&path).unwrap();
    let file = language.analyze(RepoPath::new(fixture).unwrap(), parse_file(&path).unwrap());
    (language, file)
}

/// `(unit, value)` of every function in `fixtures/<metric>/<fixture>`, below threshold or not: negative fixtures
/// give no finding, so the harness can't see a wrong count there.
pub(crate) fn function_values(
    metric: &str,
    fixture_path: &str,
    measure: impl Fn(&dyn Language, &AnalyzedFile, &Unit) -> usize,
) -> Vec<(String, usize)> {
    let (language, file) = fixture(metric, fixture_path);
    values(language, &file, measure)
}

/// `(unit, value)` of every function in `source`, which must parse without errors.
pub(crate) fn source_values(
    language: &dyn Language,
    source: &str,
    measure: impl Fn(&dyn Language, &AnalyzedFile, &Unit) -> usize,
) -> Vec<(String, usize)> {
    let name = format!("a.{}", language.extensions()[0]);
    let parsed = parse_source(language, name.clone().into(), source.to_string()).unwrap();
    assert!(!parsed.has_parse_errors(), "{source}");
    let file = language.analyze(RepoPath::new(&name).unwrap(), parsed);
    values(language, &file, measure)
}

fn values(
    language: &dyn Language,
    file: &AnalyzedFile,
    measure: impl Fn(&dyn Language, &AnalyzedFile, &Unit) -> usize,
) -> Vec<(String, usize)> {
    file.units()
        .iter()
        .filter(|unit| unit.kind == UnitKind::Function)
        .map(|unit| (unit.name.clone(), measure(language, file, unit)))
        .collect()
}

/// A Rust block that is a clone candidate (10 lines of code, 54 tokens).
pub(crate) const CLONE_BLOCK: &str = r#"{
        let mut total = 0;
        for value in values.iter() {
            total += value * 2 + 1;
        }
        if total > 100 && total < 1000 {
            total -= values.len() as i32;
        }
        println!("{}", total);
    }"#;

/// The `language` `files` (`(path, source)`) ready for the engine; they must parse without errors.
pub(crate) fn analyzed(language: &dyn Language, files: &[(&str, &str)]) -> Vec<AnalyzedFile> {
    files
        .iter()
        .map(|&(path, source)| {
            let parsed = parse_source(language, path.into(), source.to_string()).unwrap();
            assert!(!parsed.has_parse_errors(), "{source}");
            language.analyze(RepoPath::new(path).unwrap(), parsed)
        })
        .collect()
}

pub(crate) fn registry_of(metric: impl Metric + 'static) -> Registry {
    let mut registry = Registry::new();
    registry.register(Box::new(metric));
    registry
}

/// The findings of `metric` run by the engine on the `language` `files`.
fn findings(
    language: &dyn Language,
    metric: impl Metric + 'static,
    files: &[(&str, &str)],
) -> Vec<Finding> {
    run_metrics(&registry_of(metric), &analyzed(language, files))
}

pub(crate) fn cpp_findings(metric: impl Metric + 'static, files: &[(&str, &str)]) -> Vec<Finding> {
    findings(&Cpp, metric, files)
}

/// The findings of `metric` on `source` as the Rust file `a.rs`.
pub(crate) fn rust_findings(metric: impl Metric + 'static, source: &str) -> Vec<Finding> {
    findings(&Rust, metric, &[("a.rs", source)])
}
