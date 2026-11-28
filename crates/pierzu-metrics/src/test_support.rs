use pierzu_core::{AnalyzedFile, RepoPath, Unit, UnitKind};
use pierzu_lang::{Language, language_for_path, parse_file};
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
    let parsed = parse_file(&path).unwrap();
    let units = language.extract_units(&parsed);
    let file = AnalyzedFile::new(RepoPath::new(fixture).unwrap(), parsed, units);
    file.units()
        .iter()
        .filter(|unit| unit.kind == UnitKind::Function)
        .map(|unit| (unit.name.clone(), measure(language, &file, unit)))
        .collect()
}
