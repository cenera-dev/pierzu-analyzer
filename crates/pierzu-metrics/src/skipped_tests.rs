//! Skipped tests: tests marked to be left out, tests that skip themselves, and tests left in comments. Runs on
//! test code only.

use crate::presence::{LineMatch, file_and_language, file_findings};
use pierzu_core::{Ctx, Finding, Metric, Scope, Severity, TestCode};
use pierzu_lang::{Skip, SkippedTest};

pub struct SkippedTests;

impl Metric for SkippedTests {
    fn id(&self) -> &'static str {
        "skipped_tests"
    }

    fn hint(&self) -> &'static str {
        "Fix the test or the code under test, then run the test again. Delete a test that has no use."
    }

    fn version(&self) -> u32 {
        2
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

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some((file, language)) = file_and_language(ctx) else {
            return Vec::new();
        };
        let skipped = language.skipped_tests(file.parsed());
        let matches = skipped
            .iter()
            .map(|found| LineMatch {
                line: found.line,
                key: &found.key,
                severity: Severity::Warning,
                message: message(found),
            })
            .collect();
        file_findings(self, file, matches)
    }
}

fn message(found: &SkippedTest) -> String {
    let key = &found.key;
    let reason = found
        .reason
        .as_ref()
        .map(|reason| format!(": {reason}"))
        .unwrap_or_default();
    match found.how {
        Skip::Ignored => format!("test `{key}` is skipped{reason}"),
        Skip::SkippedWhenRun => format!("a test skips itself with `{key}`{reason}"),
        Skip::CommentedOut => format!("commented-out test `{key}`{reason}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::rust_findings;

    #[test]
    fn production_code_does_not_renumber_findings_in_test_code() {
        let tests = "#[cfg(test)]\nmod tests {\n    // #[test]\n}\n";
        let fingerprints = |source: &str| -> Vec<String> {
            rust_findings(SkippedTests, source)
                .iter()
                .map(|finding| finding.fingerprint().to_owned())
                .collect()
        };
        let alone = fingerprints(tests);
        assert_eq!(alone.len(), 1);
        assert_eq!(
            fingerprints(&format!("// #[test]\nfn f() {{}}\n{tests}")),
            alone
        );
    }
}
