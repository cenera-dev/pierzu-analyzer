use pierzu_core::{AnalyzedFile, ParsedFile, RepoPath, Unit, UnitKind};
use pierzu_lang::{Language, language_for_path, parse_file, parse_source};
use std::path::Path;

/// `(unit, value)` of every function in `fixtures/<metric>/<fixture>`, below threshold or not: negative fixtures
/// give no finding, so the harness can't see a wrong count there.
pub(crate) fn function_values(
    metric: &str,
    fixture: &str,
    measure: impl Fn(&dyn Language, &AnalyzedFile, &Unit) -> usize,
) -> Vec<(String, usize)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(metric)
        .join(fixture);
    let language = language_for_path(&path).unwrap();
    values(language, fixture, parse_file(&path).unwrap(), measure)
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
    values(language, &name, parsed, measure)
}

fn values(
    language: &dyn Language,
    path: &str,
    parsed: ParsedFile,
    measure: impl Fn(&dyn Language, &AnalyzedFile, &Unit) -> usize,
) -> Vec<(String, usize)> {
    let units = language.extract_units(&parsed);
    let file = AnalyzedFile::new(RepoPath::new(path).unwrap(), parsed, units);
    file.units()
        .iter()
        .filter(|unit| unit.kind == UnitKind::Function)
        .map(|unit| (unit.name.clone(), measure(language, &file, unit)))
        .collect()
}
