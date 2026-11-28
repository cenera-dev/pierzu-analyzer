//! Lint suppressions: attributes, pragmas and comments that switch a lint or warning off, test code included.

use pierzu_core::{Ctx, Finding, Location, Metric, Occurrence, Scope, Severity, TestCode};
use pierzu_lang::{SuppressionKind, language_named};

pub struct LintSuppressions;

impl Metric for LintSuppressions {
    fn id(&self) -> &'static str {
        "EH-02"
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

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some((file, file_unit, language)) = ctx.file.and_then(|file| {
            Some((
                file,
                file.file_unit()?,
                language_named(file.parsed().language())?,
            ))
        }) else {
            return Vec::new();
        };
        let suppressions = language.lint_suppressions(file.parsed());
        let occurrences = Occurrence::number(suppressions.iter().map(|found| &found.lint));
        suppressions
            .iter()
            .zip(&occurrences)
            .map(|(found, occurrence)| {
                let (severity, reach) = match found.kind {
                    SuppressionKind::CrateWide => (Severity::Error, " for the whole crate"),
                    SuppressionKind::Problem => (Severity::Warning, ""),
                    SuppressionKind::Other => (Severity::Info, ""),
                };
                let location = Location {
                    line: found.line,
                    ..file.location(file_unit)
                };
                Finding::presence(
                    self.id(),
                    self.version(),
                    location,
                    occurrence,
                    severity,
                    format!("`{}` is switched off{reach}", found.lint),
                )
            })
            .collect()
    }
}
