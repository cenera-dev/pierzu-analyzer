//! Which file of the base each file of the change comes from.

use super::similarity::{lines, similarity_from};
use crate::AnalyzedFile;
use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Above it, only files with the same name are compared line by line.
const MAX_COMPARED_PAIRS: usize = 100_000;
/// Of a thousand lines.
const MIN_SIMILARITY: usize = 500;

/// For each file of `change`, the index of the file of `base` it comes from. A base file is the origin of one file.
pub(super) fn pair(base: &[AnalyzedFile], change: &[AnalyzedFile]) -> Vec<Option<usize>> {
    let same_path = |file: &AnalyzedFile| AnalyzedFile::position(base, file.path());
    let mut pairing = Pairing {
        base,
        change,
        origins: change.iter().map(same_path).collect(),
    };
    pairing.pair_equal(|file| file.path().as_str().to_lowercase());
    pairing.pair_equal(with_plain_line_ends);
    pairing.pair_similar();
    pairing.origins
}

struct Pairing<'a> {
    base: &'a [AnalyzedFile],
    change: &'a [AnalyzedFile],
    origins: Vec<Option<usize>>,
}

impl<'a> Pairing<'a> {
    /// The base files that are not an origin yet.
    fn gone(&self) -> Vec<usize> {
        let used: HashSet<usize> = self.origins.iter().flatten().copied().collect();
        (0..self.base.len())
            .filter(|file| !used.contains(file))
            .collect()
    }

    /// Pairs the files whose `key` is the same, in path order.
    fn pair_equal<K: Eq + Hash>(&mut self, key: impl Fn(&'a AnalyzedFile) -> K) {
        let mut by_key: HashMap<K, Vec<usize>> = HashMap::new();
        for file in self.gone().into_iter().rev() {
            by_key.entry(key(&self.base[file])).or_default().push(file);
        }
        if by_key.is_empty() {
            return;
        }
        for (origin, file) in self.origins.iter_mut().zip(self.change) {
            if origin.is_none() {
                *origin = by_key.get_mut(&key(file)).and_then(Vec::pop);
            }
        }
    }

    /// Pairs the rest by their lines, the most similar first.
    fn pair_similar(&mut self) {
        let gone = self.gone();
        let added: Vec<usize> = (0..self.change.len())
            .filter(|&file| self.origins[file].is_none())
            .collect();
        if gone.is_empty() || added.is_empty() {
            return;
        }
        let compares_all = gone.len().saturating_mul(added.len()) <= MAX_COMPARED_PAIRS;
        let before: Vec<(usize, Vec<u64>)> = gone
            .iter()
            .map(|&file| (file, lines(self.base[file].parsed().source())))
            .collect();
        let mut candidates = Vec::new();
        for file in added {
            let after = lines(self.change[file].parsed().source());
            let has_its_name = |origin: usize| name(&self.base[origin]) == name(&self.change[file]);
            let found = before
                .iter()
                .filter(|(origin, _)| compares_all || has_its_name(*origin))
                .filter_map(|(origin, before)| {
                    Some((similarity_from(MIN_SIMILARITY, before, &after)?, *origin))
                });
            candidates
                .extend(found.map(|(similarity, origin)| (Reverse(similarity), file, origin)));
        }
        candidates.sort_unstable();
        let mut used = HashSet::new();
        for (_, file, origin) in candidates {
            if self.origins[file].is_none() && used.insert(origin) {
                self.origins[file] = Some(origin);
            }
        }
    }
}

fn with_plain_line_ends(file: &AnalyzedFile) -> Cow<'_, str> {
    let source = file.parsed().source();
    if source.contains('\r') {
        Cow::Owned(source.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(source)
    }
}

fn name(file: &AnalyzedFile) -> Option<&str> {
    file.path().as_str().rsplit('/').next()
}
