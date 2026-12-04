//! What the `#define` lines of a C++ project say about its export macros, which Pierzu reads like the names in
//! `ignored_macros`.

use super::macro_definitions::{MacroDefinitions, add_definition};
use crate::IgnoredMacros;
use std::collections::{BTreeMap, HashSet};

/// What the C++ files of a project say about its macros.
#[derive(Debug, Default, Clone)]
pub struct ProjectMacros {
    /// Each name that a `#define` of the project defines, and whether every one of its definitions is an export mark.
    only_export_marks: BTreeMap<String, bool>,
    /// The names in the code of the C++ files under the analyzed root that are not generated.
    used_in_code: HashSet<String>,
    /// A file or folder could not be read, so another definition can be missing.
    is_incomplete: bool,
}

impl ProjectMacros {
    /// The `#define` lines of `source`, and the names in its code when `reads_uses`.
    pub(crate) fn of_source(source: &str, reads_uses: bool) -> Self {
        let file = MacroDefinitions::of(source, reads_uses);
        Self {
            only_export_marks: file.only_export_marks,
            used_in_code: file.used_in_code.into_iter().collect(),
            is_incomplete: false,
        }
    }

    /// A definition may be missing, so no name is taken for an export macro.
    pub(crate) fn incomplete() -> Self {
        Self {
            is_incomplete: true,
            ..Self::default()
        }
    }

    /// The definitions and uses of both: a name with another definition in either is no export macro.
    pub fn merged(mut self, other: Self) -> Self {
        for (name, is_mark) in other.only_export_marks {
            add_definition(&mut self.only_export_marks, name, is_mark);
        }
        self.used_in_code.extend(other.used_in_code);
        self.is_incomplete |= other.is_incomplete;
        self
    }

    /// In name order, the object-like macros that every `#define` of the project defines as nothing, `__declspec(...)`,
    /// `__attribute__((...))`, `[[...]]` or calling conventions, and that the analyzed code uses, without the names of
    /// `configured`.
    pub fn export_macros(&self, configured: &IgnoredMacros) -> Vec<String> {
        if self.is_incomplete {
            return Vec::new();
        }
        self.only_export_marks
            .iter()
            .filter(|&(name, &is_mark)| {
                is_mark
                    && IgnoredMacros::may_be_export_macro(name)
                    && !configured.names().contains(name)
                    && self.used_in_code.contains(name)
            })
            .map(|(name, _)| name.clone())
            .collect()
    }
}
