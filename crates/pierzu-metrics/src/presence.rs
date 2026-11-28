//! What presence rules share: the matches found in one unit, turned into numbered findings. Per-unit rules match
//! a language's pattern; per-file rules report lines of the file unit.

use pierzu_core::{
    AnalyzedFile, Ctx, Finding, Location, Metric, Occurrence, Severity, TestCode, Unit,
};
use pierzu_lang::{Language, Pattern, PatternMatch, language_named, pattern_query};

/// One thing a presence rule found.
pub(crate) struct LineMatch<'a> {
    pub line: usize,
    /// Tells the match apart from others in the unit (the fingerprint's text).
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

/// One finding per match on the file unit. A metric that reads only test code numbers only the matches in it,
/// so editing production code never renumbers them.
pub(crate) fn file_findings(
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
    numbered_findings(metric, file, file_unit, matches)
}

/// One finding per match on `unit`, numbered among the matches with the same key.
fn numbered_findings(
    metric: &impl Metric,
    file: &AnalyzedFile,
    unit: &Unit,
    matches: Vec<LineMatch>,
) -> Vec<Finding> {
    let occurrences = Occurrence::number(matches.iter().map(|found| found.key));
    matches
        .into_iter()
        .zip(&occurrences)
        .map(|(found, occurrence)| {
            let location = Location {
                line: found.line,
                ..file.location(unit)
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

/// One finding per match of `pattern` in the code of the unit of `ctx` that `keep` accepts. A match belongs to the
/// innermost unit around it: matches inside a nested function are that function's, and the file unit has only
/// what is outside every function and outside test code.
pub(crate) fn pattern_findings(
    metric: &impl Metric,
    ctx: &Ctx,
    pattern: Pattern,
    keep: impl Fn(&PatternMatch) -> bool,
) -> Vec<Finding> {
    let Some(((file, language), unit)) = file_and_language(ctx).zip(ctx.unit) else {
        return Vec::new();
    };
    let Some(query) = pattern_query(language, pattern) else {
        return Vec::new();
    };
    let matches: Vec<PatternMatch> = query
        .matches(file.parsed(), &file.code_of(unit))
        .into_iter()
        .filter(|found| keep(found))
        .collect();
    let lines = matches
        .iter()
        .map(|found| LineMatch {
            line: found.node.start_position().row + 1,
            key: &found.key,
            severity: found.severity,
            message: found.message.to_owned(),
        })
        .collect();
    numbered_findings(metric, file, unit, lines)
}
