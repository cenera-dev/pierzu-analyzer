//! Names a language reads as blank space where its own rules say so.

use std::collections::BTreeSet;

/// Built only inside this crate, by the language that checks the names, so a caller cannot make a language blank a name
/// its checks would refuse.
#[derive(Debug, Clone)]
pub struct IgnoredNames(BTreeSet<String>);

impl IgnoredNames {
    pub(crate) fn of(names: impl IntoIterator<Item = String>) -> Self {
        Self(names.into_iter().collect())
    }

    pub(crate) fn insert(&mut self, name: String) {
        self.0.insert(name);
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub(crate) fn may_occur_in(&self, source: &str) -> bool {
        self.0.iter().any(|name| source.contains(name.as_str()))
    }
}

/// Fails on a name that is not a plain ASCII identifier.
pub fn check_macro_name(name: &str) -> Result<(), String> {
    if is_plain_identifier(name) {
        Ok(())
    } else {
        Err(format!(
            "{name:?} is not a macro name: use only the letters A-Z and a-z, digits and `_`, \
             and do not start with a digit"
        ))
    }
}

pub(crate) fn is_plain_identifier(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
