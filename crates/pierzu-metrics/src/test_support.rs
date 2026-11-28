use pierzu_core::{AnalyzedFile, RepoPath, Unit, UnitKind};
use pierzu_lang::{Language, language_for_path, parse_file, parse_source};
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
