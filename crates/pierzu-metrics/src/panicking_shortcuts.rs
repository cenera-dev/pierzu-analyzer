//! Panicking shortcuts: calls that crash the program instead of handling the error (`.unwrap()`, `panic!`,
//! C++ `abort()` / `exit()`), outside build scripts and compile-time initializers.

use crate::presence;
use pierzu_core::{Ctx, Finding, Metric, Scope};
use pierzu_lang::{Pattern, language_named};

pub struct PanickingShortcuts;

impl Metric for PanickingShortcuts {
    fn id(&self) -> &'static str {
        "panicking_shortcuts"
    }

    fn hint(&self) -> &'static str {
        "Return the error or handle it. Do not stop the program."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn measures_around_errors(&self) -> bool {
        true
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let in_build_script = ctx.file.is_some_and(|file| {
            language_named(file.parsed().language())
                .is_some_and(|language| language.is_build_script(file.parsed()))
        });
        if in_build_script {
            return Vec::new();
        }
        presence::pattern_findings(self, ctx, Pattern::PanickingShortcuts, |_| true)
    }
}
