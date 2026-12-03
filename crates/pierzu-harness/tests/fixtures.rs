// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::Metric;
use pierzu_harness::{CHECKED_LANGUAGES, check_fixture};
use std::path::Path;

fn assert_fixtures_pass(metric: impl Metric + 'static) {
    let id = metric.id();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(id);
    let outcome = check_fixture(Box::new(metric), &dir, CHECKED_LANGUAGES).unwrap();
    assert!(outcome.passed(), "{id} fixtures failed:\n{outcome}");
}

#[test]
fn cyclomatic_complexity() {
    assert_fixtures_pass(pierzu_metrics::Cyclomatic);
}

#[test]
fn cognitive_complexity() {
    assert_fixtures_pass(pierzu_metrics::Cognitive);
}

#[test]
fn nesting_depth() {
    assert_fixtures_pass(pierzu_metrics::NestingDepth);
}

#[test]
fn function_length() {
    assert_fixtures_pass(pierzu_metrics::FunctionLength);
}

#[test]
fn fake_implementations() {
    assert_fixtures_pass(pierzu_metrics::FakeImplementations);
}

#[test]
fn file_length() {
    assert_fixtures_pass(pierzu_metrics::FileLength);
}

#[test]
fn parameter_count() {
    assert_fixtures_pass(pierzu_metrics::ParameterCount);
}

#[test]
fn unsafe_code() {
    assert_fixtures_pass(pierzu_metrics::UnsafeCode);
}

#[test]
fn swallowed_errors() {
    assert_fixtures_pass(pierzu_metrics::SwallowedErrors::default());
}

#[test]
fn exact_clones() {
    assert_fixtures_pass(pierzu_metrics::ExactClones);
}

#[test]
fn panicking_shortcuts() {
    assert_fixtures_pass(pierzu_metrics::PanickingShortcuts);
}

#[test]
fn renamed_clones() {
    assert_fixtures_pass(pierzu_metrics::RenamedClones);
}

#[test]
fn lint_suppressions() {
    assert_fixtures_pass(pierzu_metrics::LintSuppressions);
}

#[test]
fn stubs() {
    assert_fixtures_pass(pierzu_metrics::Stubs);
}

#[test]
fn skipped_tests() {
    assert_fixtures_pass(pierzu_metrics::SkippedTests);
}

#[test]
fn tests_without_assertions() {
    assert_fixtures_pass(pierzu_metrics::TestsWithoutAssertions);
}

#[test]
fn reimplemented_helpers() {
    assert_fixtures_pass(pierzu_metrics::ReimplementedHelpers);
}
