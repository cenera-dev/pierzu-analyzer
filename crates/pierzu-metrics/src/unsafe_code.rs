//! Unsafe and type escapes: unsafe code, `transmute`, and casts that bypass the type system or can truncate.

use crate::presence;
use pierzu_core::{Ctx, Finding, Metric, Scope};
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
        presence::pattern_findings(self, ctx, Pattern::UnsafeCode, |_| true)
    }
}
