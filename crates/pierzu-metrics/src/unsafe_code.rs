//! Unsafe and type escapes: unsafe code, `transmute`, and casts that bypass the type system or can truncate.

use crate::presence;
use pierzu_core::{Ctx, Finding, Metric, Scope, Severity};
use pierzu_lang::Pattern;

pub struct UnsafeCode;

impl Metric for UnsafeCode {
    fn id(&self) -> &'static str {
        "unsafe_code"
    }

    fn hint(&self) -> &'static str {
        "Use a checked conversion or a safe interface. If you must keep it, keep it small and say why in a comment."
    }

    fn version(&self) -> u32 {
        2
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn measures_around_errors(&self) -> bool {
        true
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let Some((file, language)) = presence::file_and_language(ctx) else {
            return Vec::new();
        };
        let source = file.parsed().source();
        let syntax = language.syntax();
        presence::pattern_findings(self, ctx, Pattern::UnsafeCode, |found| {
            if syntax.removes_const_from_const_overload(found.node, source) {
                return false;
            }
            if syntax.has_safety_comment(found.node, source) {
                found.severity = Severity::Info;
            }
            true
        })
    }
}
