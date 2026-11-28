//! Unsafe and type escapes: unsafe code, `transmute`, and casts that bypass the type system or can truncate.

use crate::presence;
use pierzu_core::{Ctx, Finding, Metric, Scope};
use pierzu_lang::Pattern;

pub struct TypeEscapes;

impl Metric for TypeEscapes {
    fn id(&self) -> &'static str {
        "EH-01"
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        presence::findings(self, ctx, Pattern::TypeEscapes, |_| true)
    }
}
