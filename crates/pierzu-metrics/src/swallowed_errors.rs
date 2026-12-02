//! Swallowed errors: results and exceptions thrown away without being looked at.

use crate::presence;
use pierzu_core::{Ctx, Finding, Metric, Scope};
use pierzu_lang::Pattern;

#[derive(Debug, Default)]
pub struct SwallowedErrors {
    /// Each ignored call split into its names.
    ignore_calls: Vec<Vec<String>>,
}

impl SwallowedErrors {
    /// Doesn't report discarded results of these functions or methods (the `ignore_calls` setting). A name
    /// matches the end of the call's path: `"tx.send"` skips `tx.send(..)` and `self.tx.send(..)`,
    /// `"remove_file"` skips `fs::remove_file(..)`.
    pub fn ignoring_calls<S: AsRef<str>>(ignore_calls: impl IntoIterator<Item = S>) -> Self {
        let names = |call: &str| {
            call.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect()
        };
        Self {
            ignore_calls: ignore_calls
                .into_iter()
                .map(|call| names(call.as_ref()))
                .collect(),
        }
    }

    fn is_ignored(&self, callee: &[&str]) -> bool {
        self.ignore_calls.iter().any(|ignored| {
            let start = callee.len().checked_sub(ignored.len());
            !ignored.is_empty() && start.is_some_and(|start| callee[start..].iter().eq(ignored))
        })
    }
}

impl Metric for SwallowedErrors {
    fn id(&self) -> &'static str {
        "swallowed_errors"
    }

    fn hint(&self) -> &'static str {
        "Return the error or handle it. Do not ignore it."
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
        presence::pattern_findings(self, ctx, Pattern::SwallowedErrors, |found| {
            !found
                .callee
                .as_deref()
                .is_some_and(|callee| self.is_ignored(callee))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_calls_match_the_end_of_the_path() {
        let metric = SwallowedErrors::ignoring_calls(["tx.send", "remove_file"]);
        let ignored: [&[&str]; 4] = [
            &["tx", "send"],
            &["self", "tx", "send"],
            &["fs", "remove_file"],
            &["remove_file"],
        ];
        for callee in ignored {
            assert!(metric.is_ignored(callee), "{callee:?}");
        }
        let reported: [&[&str]; 4] = [&["rx", "send"], &["send"], &["fs", "remove_files"], &[]];
        for callee in reported {
            assert!(!metric.is_ignored(callee), "{callee:?}");
        }
    }
}
