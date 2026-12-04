//! Fingerprints: the stable identity of a finding.

use std::collections::HashMap;

use sha1::{Digest, Sha1};

use crate::RepoPath;

/// Hex SHA-1 of `metric`, `file`, `unit` and `discriminator`, joined by `\0`.
///
/// `file` is hashed as written by [`RepoPath`] (repository-relative, `/` separators), so the same finding has
/// the same fingerprint on every OS and from every working directory. Most value metrics pass `""` as
/// `discriminator`; presence rules pass an [`Occurrence`]'s key. Line numbers are deliberately not an input:
/// moving code must not make an old finding look new.
pub fn fingerprint(metric: &str, file: &RepoPath, unit: &str, discriminator: &str) -> String {
    let digest = Sha1::digest([metric, file.as_str(), unit, discriminator].join("\0"));
    // sha1 0.11's output type has no `LowerHex`, so the hex is written by hand.
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Which match of a presence rule a finding is: the matched text without whitespace, plus its occurrence
/// index among matches of the same text in the same unit (`x.unwrap()#1` is the second `x.unwrap()`). It is
/// the fingerprint's discriminator for presence rules, and is only built by [`Occurrence::number`], so the
/// index can't be miscounted by hand.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Occurrence {
    key: String,
}

impl Occurrence {
    /// Numbers the matches of one unit. `matches` MUST be the matched texts of one unit, in source order;
    /// the result has one `Occurrence` per match, in the same order. Texts that differ only in whitespace
    /// count as the same text, so reformatting (`x.unwrap()` → `x\n    .unwrap()`) keeps the fingerprint.
    pub fn number<I>(matches: I) -> Vec<Self>
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let mut seen = HashMap::<String, usize>::new();
        matches
            .into_iter()
            .map(|text| {
                let text = strip_whitespace(text.as_ref());
                let count = seen.get(&text).copied().unwrap_or(0);
                let key = format!("{text}#{count}");
                seen.insert(text, count + 1);
                Self { key }
            })
            .collect()
    }

    /// The text of a [`key`](Self::key), without the number.
    pub(crate) fn text_of(key: &str) -> &str {
        key.rsplit_once('#').map_or(key, |(text, _)| text)
    }

    /// The discriminator text, e.g. `x.unwrap()#0`.
    pub fn key(&self) -> &str {
        &self.key
    }
}

/// Removes all whitespace. Collapsing runs to one space would still tell `x.unwrap()` from `x .unwrap()`,
/// which is what a chain split over lines by rustfmt becomes.
fn strip_whitespace(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(path: &str) -> RepoPath {
        RepoPath::new(path).unwrap()
    }

    #[test]
    fn known_answer() {
        // printf 'cyclomatic_complexity\0src/a.rs\0crate::run\0' | sha1sum
        assert_eq!(
            fingerprint("cyclomatic_complexity", &p("src/a.rs"), "crate::run", ""),
            "5ca4ba83f66dfadcf3e1c9be10d596342e5433ca"
        );
        // printf 'panicking_shortcuts\0src/a.rs\0crate::run\0x.unwrap()#1' | sha1sum
        assert_eq!(
            fingerprint(
                "panicking_shortcuts",
                &p("src/a.rs"),
                "crate::run",
                "x.unwrap()#1"
            ),
            "b15dccd6d8c036d0beb9789b9189c3ddeec397fd"
        );
    }

    #[test]
    fn same_input_same_hash() {
        let a = fingerprint("cyclomatic_complexity", &p("src/a.rs"), "crate::run", "");
        let b = fingerprint("cyclomatic_complexity", &p("src/a.rs"), "crate::run", "");
        assert_eq!(a, b);
    }

    #[test]
    fn each_part_changes_the_hash() {
        let base = fingerprint("cyclomatic_complexity", &p("src/a.rs"), "crate::run", "");
        assert_ne!(
            base,
            fingerprint("cognitive_complexity", &p("src/a.rs"), "crate::run", "")
        );
        assert_ne!(
            base,
            fingerprint("cyclomatic_complexity", &p("src/b.rs"), "crate::run", "")
        );
        assert_ne!(
            base,
            fingerprint("cyclomatic_complexity", &p("src/a.rs"), "crate::go", "")
        );
        assert_ne!(
            base,
            fingerprint("cyclomatic_complexity", &p("src/a.rs"), "crate::run", "x")
        );
    }

    #[test]
    fn separator_keeps_parts_apart() {
        // Without the `\0` separator both would hash "abc".
        assert_ne!(
            fingerprint("a", &p("b"), "c", ""),
            fingerprint("a", &p("bc"), "", "")
        );
    }

    #[test]
    fn occurrences_count_per_text_in_source_order() {
        let numbered = Occurrence::number(["a()", "b()", "a()", "a()"]);
        let keys: Vec<_> = numbered.iter().map(Occurrence::key).collect();
        assert_eq!(keys, ["a()#0", "b()#0", "a()#1", "a()#2"]);
    }

    #[test]
    fn occurrence_index_changes_the_hash() {
        let numbered = Occurrence::number(["x.unwrap()", "x.unwrap()"]);
        let hash =
            |o: &Occurrence| fingerprint("panicking_shortcuts", &p("src/a.rs"), "f", o.key());
        assert_ne!(hash(&numbered[0]), hash(&numbered[1]));
    }

    #[test]
    fn whitespace_is_ignored() {
        let numbered = Occurrence::number(["  x\n    .unwrap( )\t", "x.unwrap()", "x .unwrap()"]);
        let keys: Vec<_> = numbered.iter().map(Occurrence::key).collect();
        assert_eq!(keys, ["x.unwrap()#0", "x.unwrap()#1", "x.unwrap()#2"]);
    }

    #[test]
    fn no_matches_no_occurrences() {
        assert!(Occurrence::number(Vec::<String>::new()).is_empty());
    }
}
