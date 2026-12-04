//! Stubs and placeholders: unfinished code (`todo!`, `unimplemented!`, a C++ "not implemented" throw) and
//! marker comments. A comment outside every function belongs to the file.

use crate::presence;
use pierzu_core::{Ctx, Finding, Metric, Scope};
use pierzu_lang::Pattern;

pub struct Stubs;

impl Metric for Stubs {
    fn id(&self) -> &'static str {
        "stubs"
    }

    fn hint(&self) -> &'static str {
        "Write the missing code, or remove the placeholder."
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
        presence::pattern_findings(self, ctx, Pattern::Stubs, |_| true)
    }
}
