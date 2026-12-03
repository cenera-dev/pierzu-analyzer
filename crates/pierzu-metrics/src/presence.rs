//! What presence rules share: the matches found in one unit, turned into numbered findings. Per-unit rules match
//! a language's pattern; per-file rules report lines of the file unit.

use pierzu_core::{
    AnalyzedFile, Ctx, Finding, FindingBasics, Location, Metric, Occurrence, Severity, TestCode,
    Unit, UnitKind,
};
use pierzu_lang::{Language, Pattern, PatternMatch, language_named, pattern_query};
use std::ops::Range;

/// One thing a presence rule found.
pub(crate) struct LineMatch<'a> {
    pub line: usize,
    /// Tells the match apart from others in the unit (the fingerprint's text).
    pub key: &'a str,
    pub severity: Severity,
    pub message: String,
}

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
    let parsed = file.parsed();
    matches.retain(|found| !parsed.has_unreadable_lines(&(found.line..=found.line)));
    if metric.test_code() == TestCode::Only {
        matches.retain(|found| file.is_test_line(found.line));
    }
    numbered_findings(metric, file, file_unit, matches)
}

/// One finding per match on `unit`, numbered among the matches with the same key.
pub(crate) fn numbered_findings(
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
            let basics = FindingBasics::of(metric, location, found.severity, found.message);
            Finding::presence(basics, occurrence)
        })
        .collect()
}

/// Which matches in a unit mean what they seem to mean, despite the code that the parser could not read.
struct Certainty<'a> {
    file: &'a AnalyzedFile,
    language: &'static dyn Language,
    /// A unit without parse errors, where all do.
    readable: bool,
    without_function: Vec<Range<usize>>,
}

impl<'a> Certainty<'a> {
    fn of(file: &'a AnalyzedFile, language: &'static dyn Language, unit: &Unit) -> Self {
        let readable = file.is_readable(unit);
        let without_function = match unit.kind {
            UnitKind::File if !readable => language.statements_without_function(file.parsed()),
            _ => Vec::new(),
        };
        Self {
            file,
            language,
            readable,
            without_function,
        }
    }

    fn accepts(&self, found: &PatternMatch) -> bool {
        if self.language.has_unread_callee(found.node) {
            return false;
        }
        let parsed = self.file.parsed();
        let bytes = found.node.byte_range();
        let may_have_lost_receiver =
            || self.language.is_bare_call(found.node) && parsed.may_have_lost_receiver(found.node);
        self.readable
            || !(self.is_without_function(&bytes)
                || parsed.touches_unreadable_code(&bytes)
                || may_have_lost_receiver())
    }

    fn is_without_function(&self, bytes: &Range<usize>) -> bool {
        let next = self
            .without_function
            .partition_point(|statement| statement.end <= bytes.start);
        self.without_function
            .get(next)
            .is_some_and(|statement| statement.start <= bytes.start)
    }
}

/// One finding per match of `pattern` in the code of the unit of `ctx` that `review` accepts; `review` can also change the
/// match's severity. A match belongs to the innermost unit around it: matches inside a nested function are that
/// function's, and the file unit has only what is outside every function and outside test code.
pub(crate) fn pattern_findings(
    metric: &impl Metric,
    ctx: &Ctx,
    pattern: Pattern,
    review: impl Fn(&mut PatternMatch) -> bool,
) -> Vec<Finding> {
    let Some(((file, language), unit)) = file_and_language(ctx).zip(ctx.unit) else {
        return Vec::new();
    };
    let Some(query) = pattern_query(language, pattern) else {
        return Vec::new();
    };
    let mut matches = query.matches(file.parsed(), &file.code_of(unit));
    matches.retain_mut(|found| review(found));
    if matches.is_empty() {
        return Vec::new();
    }
    let certainty = Certainty::of(file, language, unit);
    matches.retain(|found| certainty.accepts(found));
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
