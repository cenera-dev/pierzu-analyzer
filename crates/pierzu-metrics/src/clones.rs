//! What exact and renamed clone detection share: the candidates (blocks of measurable functions with enough code),
//! their groups by token stream, the maximality rule, and the findings of a group.

use crate::threshold;
use pierzu_core::{AnalyzedFile, Ctx, Finding, Location, Metric, Thresholds, Unit, UnitKind};
use pierzu_lang::{CodeLines, Language, Stream, Token, language_named, tokens};
use rayon::prelude::*;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::ops::Range;

const MIN_LOC: usize = 6;
const MIN_TOKENS: usize = 50;

/// Any group is a Warning.
pub(crate) const THRESHOLDS: Thresholds = Thresholds {
    warn: 2.0,
    error: f64::INFINITY,
};

type Hash = [u8; 20];

/// A clone candidate.
pub(crate) struct Fragment<'a> {
    file: &'a AnalyzedFile,
    unit: &'a Unit,
    /// The line of its `{`.
    line: usize,
    /// The nearest candidate it lies in.
    parent: Option<usize>,
    /// Hashes of the streams, not the streams: nested blocks would hold their tokens again for each level.
    exact_hash: Hash,
    normalized_hash: Hash,
}

impl Fragment<'_> {
    fn hash(&self, stream: Stream) -> &Hash {
        match stream {
            Stream::Exact => &self.exact_hash,
            Stream::Normalized => &self.normalized_hash,
        }
    }

    fn language(&self) -> &'static str {
        self.file.parsed().language()
    }
}

/// The candidates of `files`, file by file in source order.
pub(crate) fn fragments(files: &[AnalyzedFile]) -> Vec<Fragment<'_>> {
    let per_file: Vec<Vec<Fragment>> = files
        .par_iter()
        .map(|file| match language_named(file.parsed().language()) {
            Some(language) => file_fragments(language, file),
            None => Vec::new(),
        })
        .collect();
    let mut fragments = Vec::new();
    for mut file_fragments in per_file {
        let offset = fragments.len();
        for fragment in &mut file_fragments {
            fragment.parent = fragment.parent.map(|parent| parent + offset);
        }
        fragments.append(&mut file_fragments);
    }
    fragments
}

/// The file's candidates, parents numbered within the file. The file is tokenized once; each block takes its
/// slice of the tokens.
fn file_fragments<'a>(language: &dyn Language, file: &'a AnalyzedFile) -> Vec<Fragment<'a>> {
    let parsed = file.parsed();
    let root = parsed.tree().root_node();
    let tokens = tokens(language, root, parsed.source());
    let lines = CodeLines::new(language, parsed);
    let measurable: Vec<bool> = file
        .units()
        .iter()
        .map(|unit| file.is_measurable(unit))
        .collect();
    let syntax = language.syntax();
    let mut fragments = Vec::new();
    let mut cursor = root.walk();
    let mut stack = vec![(root, None)];
    while let Some((node, parent)) = stack.pop() {
        let bytes = node.byte_range();
        let mut enclosing = parent;
        if syntax.is_block(node)
            && let Some(unit) = owner(file, &measurable, &bytes)
        {
            let tokens = within(&tokens, &bytes);
            if tokens.len() >= MIN_TOKENS && lines.count(bytes, &[]) >= MIN_LOC {
                enclosing = Some(fragments.len());
                fragments.push(Fragment {
                    file,
                    unit,
                    line: node.start_position().row + 1,
                    parent,
                    exact_hash: hash(tokens, Stream::Exact),
                    normalized_hash: hash(tokens, Stream::Normalized),
                });
            }
        }
        let start = stack.len();
        stack.extend(
            node.named_children(&mut cursor)
                .map(|child| (child, enclosing)),
        );
        stack[start..].reverse();
    }
    fragments
}

/// The innermost function holding `bytes`, when it is measurable. Units are in source order, so the innermost
/// is the last one that starts before `bytes` and contains it.
fn owner<'a>(
    file: &'a AnalyzedFile,
    measurable: &[bool],
    bytes: &Range<usize>,
) -> Option<&'a Unit> {
    let units = file.units();
    let before = units.partition_point(|unit| unit.bytes.start <= bytes.start);
    let index = (0..before).rev().find(|&index| {
        let unit = &units[index];
        unit.kind == UnitKind::Function
            && unit.node_bytes.start <= bytes.start
            && bytes.end <= unit.node_bytes.end
    })?;
    measurable[index].then_some(&units[index])
}

/// The tokens starting inside `bytes`; `tokens` are in source order.
fn within<'t, 'a>(tokens: &'t [Token<'a>], bytes: &Range<usize>) -> &'t [Token<'a>] {
    let from = tokens.partition_point(|token| token.start < bytes.start);
    let to = tokens.partition_point(|token| token.start < bytes.end);
    &tokens[from..to]
}

/// SHA-1 of the stream, `\0` after each token.
fn hash(tokens: &[Token], stream: Stream) -> Hash {
    let mut hasher = Sha1::new();
    for token in tokens {
        for part in token.parts(stream) {
            hasher.update(part);
        }
        hasher.update("\0");
    }
    hasher.finalize().into()
}

/// The groups of two or more candidates of one language with the same stream, members in source order, without
/// the groups that maximality leaves to an outer one.
pub(crate) fn clone_groups(fragments: &[Fragment], stream: Stream) -> Vec<Vec<usize>> {
    let mut by_hash: HashMap<(&str, &Hash), Vec<usize>> = HashMap::new();
    for (index, fragment) in fragments.iter().enumerate() {
        by_hash
            .entry((fragment.language(), fragment.hash(stream)))
            .or_default()
            .push(index);
    }
    let mut groups: Vec<Vec<usize>> = by_hash
        .into_values()
        .filter(|members| members.len() >= 2)
        .collect();
    groups.sort_unstable();
    let mut group_of = vec![None; fragments.len()];
    for (group, members) in groups.iter().enumerate() {
        for &member in members {
            group_of[member] = Some(group);
        }
    }
    (0..groups.len())
        .filter(|&group| !is_implied(fragments, &groups, &group_of, group))
        .map(|group| groups[group].clone())
        .collect()
}

/// Whether each member of `group` lies inside a different member of one outer group of the same size: the
/// outer group already reports that code. Inner copies repeated within one outer member are still reported.
fn is_implied(
    fragments: &[Fragment],
    groups: &[Vec<usize>],
    group_of: &[Option<usize>],
    group: usize,
) -> bool {
    let members = &groups[group];
    ancestors(fragments, members[0])
        .filter_map(|ancestor| group_of[ancestor])
        .any(|outer| {
            if groups[outer].len() != members.len() {
                return false;
            }
            let mut containers: Vec<usize> = members
                .iter()
                .filter_map(|&member| {
                    ancestors(fragments, member).find(|&ancestor| group_of[ancestor] == Some(outer))
                })
                .collect();
            containers.sort_unstable();
            containers.dedup();
            containers.len() == members.len()
        })
}

fn ancestors<'f>(fragments: &'f [Fragment], index: usize) -> impl Iterator<Item = usize> + 'f {
    std::iter::successors(fragments[index].parent, |&parent| fragments[parent].parent)
}

/// One finding per member of each group, valued at the group size, listing the other members. The
/// discriminator is the stream's hash, numbered (`#1`, ...) when one unit holds several copies.
pub(crate) fn findings(
    metric: &dyn Metric,
    ctx: &Ctx,
    fragments: &[Fragment],
    groups: &[Vec<usize>],
    stream: Stream,
    what: &str,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for members in groups {
        let hash = hex(fragments[members[0]].hash(stream));
        let described: Vec<String> = members
            .iter()
            .map(|&member| describe(&fragments[member]))
            .collect();
        for (position, &member) in members.iter().enumerate() {
            let fragment = &fragments[member];
            let same_unit = members[..position]
                .iter()
                .filter(|&&other| same_place(fragment, &fragments[other]))
                .count();
            let discriminator = match same_unit {
                0 => hash.clone(),
                n => format!("{hash}#{n}"),
            };
            let others: Vec<&str> = described
                .iter()
                .enumerate()
                .filter(|&(other, _)| other != position)
                .map(|(_, text)| text.as_str())
                .collect();
            findings.extend(threshold::discriminated_finding(
                metric,
                ctx,
                Location {
                    line: fragment.line,
                    ..fragment.file.location(fragment.unit)
                },
                &discriminator,
                members.len(),
                &format!("{what} of {}; group size", others.join(", ")),
            ));
        }
    }
    findings
}

fn hex(hash: &Hash) -> String {
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn same_place(a: &Fragment, b: &Fragment) -> bool {
    a.file.path() == b.file.path() && a.unit.name == b.unit.name
}

fn describe(fragment: &Fragment) -> String {
    format!(
        "{}:{} {}",
        fragment.file.path(),
        fragment.line,
        fragment.unit.name
    )
}

#[cfg(test)]
mod tests {
    use crate::ExactClones;
    use pierzu_core::{AnalyzedFile, Finding, Registry, RepoPath, run_metrics};
    use pierzu_lang::{Language, Rust, parse_source};
    use std::collections::HashSet;

    const BLOCK: &str = r#"{
        let mut total = 0;
        for value in values.iter() {
            total += value * 2 + 1;
        }
        if total > 100 && total < 1000 {
            total -= values.len() as i32;
        }
        println!("{}", total);
    }"#;

    fn findings(source: &str) -> Vec<Finding> {
        let parsed = parse_source(&Rust, "a.rs".into(), source.to_string()).unwrap();
        let units = Rust.extract_units(&parsed);
        let files = [AnalyzedFile::new(
            RepoPath::new("a.rs").unwrap(),
            parsed,
            units,
        )];
        let mut registry = Registry::new();
        registry.register(Box::new(ExactClones));
        run_metrics(&registry, &files)
    }

    #[test]
    fn copies_repeated_inside_one_outer_clone_are_reported_with_their_own_fingerprints() {
        let function =
            |name| format!("fn {name}(values: &[i32]) {{\n    {BLOCK}\n    {BLOCK}\n}}\n");
        let findings = findings(&(function("f") + &function("g")));
        let values: Vec<(&str, usize, f64)> = findings
            .iter()
            .map(|finding| (finding.unit(), finding.line(), finding.value()))
            .collect();
        assert_eq!(
            values,
            [
                ("a::f", 1, 2.0),
                ("a::f", 2, 4.0),
                ("a::f", 12, 4.0),
                ("a::g", 23, 2.0),
                ("a::g", 24, 4.0),
                ("a::g", 34, 4.0),
            ]
        );
        let fingerprints: HashSet<&str> = findings.iter().map(Finding::fingerprint).collect();
        assert_eq!(fingerprints.len(), findings.len());
    }

    #[test]
    fn the_message_lists_the_other_members() {
        let source = format!("fn f(values: &[i32]) {BLOCK}\nfn g(values: &[i32]) {BLOCK}\n");
        let findings = findings(&source);
        let messages: Vec<&str> = findings.iter().map(Finding::message).collect();
        assert_eq!(
            messages,
            [
                "exact clone of a.rs:11 a::g; group size 2 (threshold 2)",
                "exact clone of a.rs:1 a::f; group size 2 (threshold 2)",
            ]
        );
    }
}
