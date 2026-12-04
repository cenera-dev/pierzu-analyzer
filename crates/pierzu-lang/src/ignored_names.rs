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
