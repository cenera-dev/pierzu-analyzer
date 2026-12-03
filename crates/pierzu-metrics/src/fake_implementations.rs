//! Fake implementations: a function that ignores its input and returns a constant looks done but does nothing.

use crate::presence::{LineMatch, file_and_language, numbered_findings};
use pierzu_core::{
    AnalyzedFile, Ctx, Finding, Metric, Scope, Severity, Unit, UnitKind, without_number,
};
use pierzu_lang::Language;

pub struct FakeImplementations;

impl Metric for FakeImplementations {
    fn id(&self) -> &'static str {
        "fake_implementations"
    }

    fn hint(&self) -> &'static str {
        "Write the code that uses the parameters, or remove the parameters that the function does not need."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some(((file, language), unit)) = file_and_language(ctx).zip(ctx.unit) else {
            return Vec::new();
        };
        if unit.kind != UnitKind::Function {
            return Vec::new();
        }
        let syntax = language.syntax();
        let function = file.node(unit);
        let source = file.parsed().source();
        if !syntax.returns_only_a_constant(function, source)
            || syntax.may_return_a_constant_on_purpose(function, source)
        {
            return Vec::new();
        }
        let ignored: Vec<String> = syntax
            .parameters(function, source)
            .into_iter()
            .filter_map(|parameter| syntax.name_of_parameter_to_read(parameter, source))
            .map(|name| format!("`{name}`"))
            .collect();
        // The lookup reads every file, so it runs last, for the few functions that are left.
        if ignored.is_empty() || may_override_unseen(language, file, unit, ctx.all_files) {
            return Vec::new();
        }
        // At most one finding per function: a renamed parameter keeps the fingerprint.
        let found = LineMatch {
            line: unit.name_line,
            key: "returns a constant",
            severity: Severity::Info,
            message: format!("returns a constant and ignores {}", ignored.join(", ")),
        };
        numbered_findings(self, file, unit, vec![found])
    }
}

/// Whether `unit` is a C++ member defined outside its class (`int B::total() {..}`) that can override a virtual method
/// which only its class declares: unless a class of the project declares it as a plain member. The lookup reads every
/// file, so callers run it last.
pub(crate) fn may_override_unseen(
    language: &dyn Language,
    file: &AnalyzedFile,
    unit: &Unit,
    all_files: &[AnalyzedFile],
) -> bool {
    let source = file.parsed().source();
    language
        .syntax()
        .is_defined_with_its_scope(file.node(unit), source)
        && !language.declares_plain_member(without_number(&unit.name), all_files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{cpp_findings, rust_findings};

    fn messages(findings: &[Finding]) -> Vec<&str> {
        findings.iter().map(Finding::message).collect()
    }

    #[test]
    fn the_message_names_every_ignored_parameter() {
        let rust = "fn ratio(_total: u32, parts: u32, mut weight: u32) -> u32 {\n    1\n}\n";
        assert_eq!(
            messages(&rust_findings(FakeImplementations, rust)),
            ["returns a constant and ignores `parts`, `weight`"]
        );
        let cpp = "int ratio(int, int parts) { return 1; }\n";
        assert_eq!(
            messages(&cpp_findings(FakeImplementations, &[("a.cpp", cpp)])),
            ["returns a constant and ignores `parts`"]
        );
    }
}
