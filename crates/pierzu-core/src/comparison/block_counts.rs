use std::collections::HashMap;

/// How often the code has each block that can be a clone, whether a clone metric reports it or not.
#[derive(Debug, PartialEq, Eq)]
pub struct BlockCounts {
    /// By the text with the names replaced.
    by_normalized: HashMap<String, usize>,
    normalized_of_exact: HashMap<String, String>,
}

impl BlockCounts {
    /// `blocks` are the identities of the exact and of the normalized text of each block.
    pub fn new(blocks: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut counts = Self {
            by_normalized: HashMap::new(),
            normalized_of_exact: HashMap::new(),
        };
        for (exact, normalized) in blocks {
            *counts.by_normalized.entry(normalized.clone()).or_default() += 1;
            counts.normalized_of_exact.insert(exact, normalized);
        }
        counts
    }

    /// The normalized identity of the group that a clone metric reports as `group`.
    pub(super) fn normalized<'a>(&'a self, group: &'a str) -> &'a str {
        self.normalized_of_exact
            .get(group)
            .map_or(group, String::as_str)
    }

    pub(super) fn count(&self, normalized: &str) -> usize {
        self.by_normalized
            .get(normalized)
            .copied()
            .unwrap_or_default()
    }
}
