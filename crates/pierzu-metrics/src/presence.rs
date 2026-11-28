//! What presence rules share: the language's matches of a pattern in one unit, turned into findings.

use pierzu_core::{Ctx, Finding, Location, Metric, Occurrence, UnitKind};
use pierzu_lang::{Pattern, PatternMatch, language_named, pattern_query};
use std::ops::Range;

/// One finding per match of `pattern` in the unit of `ctx` that `keep` accepts. A match belongs to the
/// innermost unit around it: matches inside a nested function are that function's, and the file unit has only
/// what is outside every function and outside test code.
pub(crate) fn findings(
    metric: &impl Metric,
    ctx: &Ctx,
    pattern: Pattern,
    keep: impl Fn(&PatternMatch) -> bool,
) -> Vec<Finding> {
    let (Some(file), Some(unit)) = (ctx.file, ctx.unit) else {
        return Vec::new();
    };
    let Some(language) = language_named(file.parsed().language()) else {
        return Vec::new();
    };
    let Some(query) = pattern_query(language, pattern) else {
        return Vec::new();
    };
    let mut elsewhere: Vec<Range<usize>> = file
        .units()
        .iter()
        .filter(|other| {
            other.kind == UnitKind::Function
                && !std::ptr::eq(*other, unit)
                && unit.node_bytes.start <= other.node_bytes.start
                && other.node_bytes.end <= unit.node_bytes.end
        })
        .map(|other| other.node_bytes.clone())
        .collect();
    if unit.kind == UnitKind::File {
        elsewhere.extend(language.test_ranges(file.parsed()));
    }
    let matches: Vec<PatternMatch> = query
        .matches(file.node(unit), file.parsed().source(), &elsewhere)
        .into_iter()
        .filter(|found| keep(found))
        .collect();
    let occurrences = Occurrence::number(matches.iter().map(|found| &found.key));
    matches
        .iter()
        .zip(&occurrences)
        .map(|(found, occurrence)| {
            let location = Location {
                line: found.node.start_position().row + 1,
                ..file.location(unit)
            };
            Finding::presence(
                metric.id(),
                metric.version(),
                location,
                occurrence,
                found.severity,
                found.message.to_owned(),
            )
        })
        .collect()
}
