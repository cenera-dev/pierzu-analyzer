//! Tests without assertions: tests that pass whatever the code under test does. Runs on test code only.

use crate::presence::{LineMatch, file_and_language, file_findings};
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope, Severity, TestCode};

pub struct TestsWithoutAssertions;

impl Metric for TestsWithoutAssertions {
    fn id(&self) -> &'static str {
        "tests_without_assertions"
    }

    fn hint(&self) -> &'static str {
        "Check the result of the code under test with an assertion, or delete the test."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerFile
    }

    fn test_code(&self) -> TestCode {
        TestCode::Only
    }

    fn measures_around_errors(&self) -> bool {
        true
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            assertion_macros: Some(Vec::new()),
            ..MetricConfig::default()
        }
    }

    /// A skipped test is `skipped_tests`' finding, not this one.
    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some((file, language)) = file_and_language(ctx) else {
            return Vec::new();
        };
        let added = ctx.config.assertion_macros.as_deref().unwrap_or_default();
        let tests = language.tests_without_assertions(file.parsed(), added);
        if tests.is_empty() {
            return Vec::new();
        }
        let skipped = language.skipped_tests(file.parsed());
        let matches = tests
            .iter()
            .filter(|test| !skipped.iter().any(|skip| test.lines.contains(&skip.line)))
            .map(|test| LineMatch {
                line: *test.lines.start(),
                key: &test.name,
                severity: Severity::Info,
                message: format!(
                    "test `{}` has no assertion; it passes whatever the code does",
                    test.name
                ),
            })
            .collect();
        file_findings(self, file, matches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::rust_findings;
    use pierzu_core::{Registry, RepoPath, run_metrics};
    use pierzu_lang::{Language, Rust, parse_source};

    #[test]
    fn a_skipped_test_is_left_to_skipped_tests() {
        let source = "#[cfg(test)]\nmod tests {\n    #[test]\n    #[ignore]\n    fn slow() {\n        run();\n    }\n    #[test]\n    fn fast() {\n        run();\n    }\n}\n";
        let findings = rust_findings(TestsWithoutAssertions, source);
        let lines: Vec<usize> = findings.iter().map(Finding::line).collect();
        assert_eq!(lines, [8]);
        assert_eq!(
            findings[0].message(),
            "test `fast` has no assertion; it passes whatever the code does"
        );
    }

    #[test]
    fn a_project_adds_its_own_assertion_names() {
        let source = "#[test]\nfn checked() {\n    ensure_total!(1);\n}\n";
        assert_eq!(rust_findings(TestsWithoutAssertions, source).len(), 1);
        let parsed = parse_source(&Rust, "a.rs".into(), source.to_owned()).unwrap();
        let file = Rust.analyze(RepoPath::new("a.rs").unwrap(), parsed);
        let config = MetricConfig {
            assertion_macros: Some(vec!["ensure".to_owned()]),
            ..MetricConfig::default()
        };
        let mut registry = Registry::new();
        registry.register_with(Box::new(TestsWithoutAssertions), config);
        assert!(run_metrics(&registry, &[file]).is_empty());
    }
}
