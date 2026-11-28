//! What per-file presence rules share: the file and its language, and one finding per match on a line.

use pierzu_core::{AnalyzedFile, Ctx, Finding, Location, Metric, Occurrence, Severity, TestCode};
use pierzu_lang::{Language, language_named};

/// One thing a per-file rule found.
pub(crate) struct LineMatch<'a> {
    pub line: usize,
    /// Tells the match apart from others in the file (the fingerprint's text).
    pub key: &'a str,
    pub severity: Severity,
    pub message: String,
}

/// The file of a per-file run and its language.
pub(crate) fn file_and_language<'a>(
    ctx: &Ctx<'a>,
) -> Option<(&'a AnalyzedFile, &'static dyn Language)> {
    let file = ctx.file?;
    Some((file, language_named(file.parsed().language())?))
}

/// One presence finding per match, on the file unit, numbered among matches with the same key. A metric that
/// reads only test code numbers only the matches in it, so editing production code never renumbers them.
pub(crate) fn findings(
    metric: &impl Metric,
    file: &AnalyzedFile,
    mut matches: Vec<LineMatch>,
) -> Vec<Finding> {
    let Some(file_unit) = file.file_unit() else {
        return Vec::new();
    };
    if metric.test_code() == TestCode::Only {
        matches.retain(|found| file.is_test_line(found.line));
    }
    let occurrences = Occurrence::number(matches.iter().map(|found| found.key));
    matches
        .into_iter()
        .zip(&occurrences)
        .map(|(found, occurrence)| {
            let location = Location {
                line: found.line,
                ..file.location(file_unit)
            };
            Finding::presence(
                metric.id(),
                metric.version(),
                location,
                occurrence,
                found.severity,
                found.message,
            )
        })
        .collect()
}
