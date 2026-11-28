//! What value metrics share: comparing a measured value with the configured thresholds.

use pierzu_core::{AnalyzedFile, Ctx, Finding, FindingBasics, Location, Metric, Unit, UnitKind};
use pierzu_lang::{Language, language_named};

/// The finding of a per-unit metric that measures functions only: `measure` gives the function's value.
pub(crate) fn per_function(
    metric: &dyn Metric,
    ctx: &Ctx,
    what: &str,
    measure: impl FnOnce(&dyn Language, &AnalyzedFile, &Unit) -> usize,
) -> Vec<Finding> {
    per_function_at(metric, ctx, what, |language, file, unit| {
        (measure(language, file, unit), unit.name_line)
    })
}

/// Like [`per_function`], for a finding that points at a line of its own: `measure` gives the value and the line.
pub(crate) fn per_function_at(
    metric: &dyn Metric,
    ctx: &Ctx,
    what: &str,
    measure: impl FnOnce(&dyn Language, &AnalyzedFile, &Unit) -> (usize, usize),
) -> Vec<Finding> {
    let (Some(file), Some(unit)) = (ctx.file, ctx.unit) else {
        return Vec::new();
    };
    let Some(language) = language_named(file.parsed().language()) else {
        return Vec::new();
    };
    if unit.kind != UnitKind::Function {
        return Vec::new();
    }
    let (value, line) = measure(language, file, unit);
    let location = Location {
        line,
        ..file.location(unit)
    };
    finding(metric, ctx, Measured::new(location, what, value))
}

/// A value measured at `location`, described as `"<what> <value>"`.
pub(crate) struct Measured<'a> {
    pub location: Location,
    /// Tells apart several findings of one metric in one unit; `""` when there is at most one.
    pub discriminator: &'a str,
    pub what: &'a str,
    pub value: usize,
}

impl<'a> Measured<'a> {
    /// The one finding a metric reports on a unit.
    pub fn new(location: Location, what: &'a str, value: usize) -> Self {
        Self {
            location,
            discriminator: "",
            what,
            value,
        }
    }
}

/// The finding for a measured value that reaches a threshold, described as `"<what> <value> (threshold
/// <threshold>)"`. Values beyond `u32::MAX` count as `u32::MAX`.
pub(crate) fn finding(metric: &dyn Metric, ctx: &Ctx, measured: Measured) -> Vec<Finding> {
    let value = f64::from(u32::try_from(measured.value).unwrap_or(u32::MAX));
    let Some((severity, threshold)) = ctx.config.thresholds.and_then(|t| t.classify(value)) else {
        return Vec::new();
    };
    let message = format!("{} {value} (threshold {threshold})", measured.what);
    let basics = FindingBasics::of(metric, measured.location, severity, message);
    vec![Finding::measured(
        basics,
        measured.discriminator,
        value,
        Some(threshold),
    )]
}
