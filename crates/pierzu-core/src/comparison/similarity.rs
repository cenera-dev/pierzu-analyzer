//! How much two texts have in common, as a multiset of hashed parts.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Blank lines and the white space around a line do not count.
pub(super) fn lines(text: &str) -> Vec<u64> {
    sorted_hashes(text.lines().map(str::trim))
}

/// The names, keywords and numbers.
pub(super) fn words(text: &str) -> Vec<u64> {
    sorted_hashes(text.split(|character: char| !character.is_alphanumeric() && character != '_'))
}

fn sorted_hashes<'a>(parts: impl Iterator<Item = &'a str>) -> Vec<u64> {
    let mut hashes: Vec<u64> = parts
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut hasher = DefaultHasher::new();
            part.hash(&mut hasher);
            hasher.finish()
        })
        .collect();
    hashes.sort_unstable();
    hashes
}

/// How many of a thousand parts of the longer one are in the other one.
pub(super) fn similarity(one: &[u64], other: &[u64]) -> usize {
    match one.len().max(other.len()) {
        0 => 0,
        longer => shared_parts(one, other) * 1000 / longer,
    }
}

/// Their similarity, when it is at least `min`.
pub(super) fn similarity_from(min: usize, one: &[u64], other: &[u64]) -> Option<usize> {
    let (shorter, longer) = (one.len().min(other.len()), one.len().max(other.len()));
    if shorter * 1000 < min * longer {
        return None;
    }
    Some(similarity(one, other)).filter(|&found| found >= min)
}

/// How many parts two sorted lists share, each part counted once per copy.
pub fn shared_parts(one: &[u64], other: &[u64]) -> usize {
    let mut other = other.iter().peekable();
    one.iter()
        .filter(|part| {
            while other.next_if(|next| next < part).is_some() {}
            other.next_if_eq(part).is_some()
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_parts_are_counted_once_per_copy() {
        assert_eq!(shared_parts(&[1, 1, 2, 5], &[1, 2, 2, 5, 6]), 3);
        assert_eq!(shared_parts(&[], &[1]), 0);
        assert_eq!(shared_parts(&[1], &[]), 0);
    }

    #[test]
    fn the_minimum_is_enough() {
        assert_eq!(similarity_from(500, &[1], &[1, 2]), Some(500));
        assert_eq!(similarity_from(501, &[1], &[1, 2]), None);
        assert_eq!(similarity_from(500, &[1, 3], &[2, 4]), None);
        assert_eq!(similarity_from(0, &[], &[]), Some(0));
    }

    #[test]
    fn words_are_names_keywords_and_numbers() {
        assert_eq!(words("if (a_b>1) {\n}"), words("1 a_b if"));
        assert_eq!(words("{ ( ) }"), []);
        assert_ne!(words("a_b"), words("a b"));
    }
}
