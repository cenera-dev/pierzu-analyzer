//! Lint suppressions: attributes, pragmas and comments that switch a lint or warning off, test code included.

use crate::presence::{LineMatch, file_and_language, file_findings};
use pierzu_core::{Ctx, Finding, Metric, Scope, Severity, TestCode};
use pierzu_lang::SuppressionKind;

pub struct LintSuppressions;

impl Metric for LintSuppressions {
    fn id(&self) -> &'static str {
        "lint_suppressions"
    }

    fn hint(&self) -> &'static str {
        "Fix the code that the lint reports, then remove the suppression."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerFile
    }

    fn test_code(&self) -> TestCode {
        TestCode::Include
    }

    fn measures_around_errors(&self) -> bool {
        true
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some((file, language)) = file_and_language(ctx) else {
            return Vec::new();
        };
        let suppressions = language.lint_suppressions(file.parsed());
        let matches = suppressions
            .iter()
            .map(|found| {
                let (severity, reach) = match found.kind {
                    SuppressionKind::CrateWide => (Severity::Error, " for the whole crate"),
                    SuppressionKind::Problem => (Severity::Warning, ""),
                    SuppressionKind::Other => (Severity::Info, ""),
                };
                LineMatch {
                    line: found.line,
                    key: &found.lint,
                    severity,
                    message: format!("`{}` is switched off{reach}", found.lint),
                }
            })
            .collect();
        file_findings(self, file, matches)
    }
}
