//! What value metrics share: comparing a measured value with the configured thresholds.

use pierzu_core::{AnalyzedFile, Ctx, Finding, Location, Metric, Unit, UnitKind};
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
    finding(metric, ctx, location, value, what)
}

/// The finding for `value` at `location` when it reaches a threshold, described as `"<what> <value> (threshold
/// <threshold>)"`.
pub(crate) fn finding(
    metric: &dyn Metric,
    ctx: &Ctx,
    location: Location,
    value: usize,
    what: &str,
) -> Vec<Finding> {
    discriminated_finding(metric, ctx, location, "", value, what)
}

/// [`finding`] with a fingerprint discriminator, for metrics that report several findings per unit.
pub(crate) fn discriminated_finding(
    metric: &dyn Metric,
    ctx: &Ctx,
    location: Location,
    discriminator: &str,
    value: usize,
    what: &str,
) -> Vec<Finding> {
    let value = value as f64;
    let Some((severity, threshold)) = ctx.config.thresholds.and_then(|t| t.classify(value)) else {
        return Vec::new();
    };
    vec![Finding::measured(
        metric.id(),
        metric.version(),
        location,
        discriminator,
        value,
        Some(threshold),
        severity,
        format!("{what} {value} (threshold {threshold})"),
    )]
}
