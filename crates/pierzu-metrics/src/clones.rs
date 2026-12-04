//! What exact and renamed clone detection share: the candidates (blocks of measurable functions with enough code),
//! their groups by token stream, the maximality rule, and the findings of a group.

use crate::threshold::{self, Measured};
use pierzu_core::{
    AnalyzedFile, BlockCounts, Ctx, Finding, Location, Metric, ParsedFile, Severity, Thresholds,
    Unit, without_number,
};
use pierzu_lang::{
    CodeLines, ConstDeclaration, Language, Stream, Token, file_tokens, language_named,
};
use rayon::prelude::*;
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

const MIN_LINES_OF_CODE: usize = 6;
const MIN_TOKENS: usize = 50;

/// Any group reaches `warn`.
pub(crate) const THRESHOLDS: Thresholds = Thresholds {
    warn: 2.0,
    error: f64::INFINITY,
};

pub(crate) type Hash = [u8; 20];

/// A clone candidate.
pub(crate) struct Fragment<'a> {
    file: &'a AnalyzedFile,
    unit: &'a Unit,
    /// The line of its `{`.
    line: usize,
    start_byte: usize,
    /// The nearest candidate it lies in.
    parent: Option<usize>,
    /// Hashes of the streams, not the streams: nested blocks would hold their tokens again for each level.
    exact_hash: Hash,
    normalized_hash: Hash,
}

impl Fragment<'_> {
    pub(crate) fn hash(&self, stream: Stream) -> &Hash {
        match stream {
            Stream::Exact => &self.exact_hash,
            Stream::Normalized => &self.normalized_hash,
        }
    }

    fn language(&self) -> &'static str {
        self.file.parsed().language()
    }

    /// The declaration of the function whose whole body the fragment is, in a language with const overloads.
    fn const_declaration(&self) -> Option<ConstDeclaration> {
        let function = self.file.node(self.unit);
        let body = function.child_by_field_name("body")?;
        if body.start_byte() != self.start_byte {
            return None;
        }
        language_named(self.language())?
            .syntax()
            .const_declaration(function, self.file.parsed().source())
    }
}

/// How a clone metric compares blocks, what it calls a copy (`"exact clone"`), and how serious a group below
/// `error` is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Comparison {
    pub stream: Stream,
    pub what: &'static str,
    pub at_warn: Severity,
}

/// The findings of a clone metric, for the groups `reported` accepts.
pub(crate) fn report(
    metric: &dyn Metric,
    ctx: &Ctx,
    comparison: Comparison,
    reported: impl Fn(&[Fragment], &[usize]) -> bool,
) -> Vec<Finding> {
    let fragments = fragments(ctx.all_files);
    clone_groups(&fragments, comparison.stream, reported).findings(metric, ctx, comparison)
}

/// How often `files` have each block that can be a clone.
pub fn block_counts(files: &[AnalyzedFile]) -> BlockCounts {
    BlockCounts::new(fragments(files).iter().map(|fragment| {
        let identity = |stream| hex(fragment.hash(stream));
        (identity(Stream::Exact), identity(Stream::Normalized))
    }))
}

/// By function name, the renamed-clone identities of the candidates of `file`: two functions that share one are in a
/// group of a clone metric, unless it rejects the group.
pub(crate) fn blocks_by_function(file: &AnalyzedFile) -> HashMap<&str, HashSet<Hash>> {
    let mut blocks: HashMap<&str, HashSet<Hash>> = HashMap::new();
    for fragment in fragments(std::slice::from_ref(file)) {
        let unit = fragment.unit.name.as_str();
        blocks
            .entry(unit)
            .or_default()
            .insert(fragment.normalized_hash);
    }
    blocks
}

/// The candidates of `files`, file by file in source order.
fn fragments(files: &[AnalyzedFile]) -> Vec<Fragment<'_>> {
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
    let tokens = file_tokens(language, parsed);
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
            && let Some(owner) = file
                .innermost_function(&bytes)
                .filter(|&owner| measurable[owner])
        {
            let tokens = within(&tokens, &bytes);
            let size = tokens.len() - blanked_in(parsed, &bytes);
            if size >= MIN_TOKENS && lines.count(&bytes.into()) >= MIN_LINES_OF_CODE {
                enclosing = Some(fragments.len());
                fragments.push(Fragment {
                    file,
                    unit: &file.units()[owner],
                    line: node.start_position().row + 1,
                    start_byte: node.start_byte(),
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

/// How many of the tokens inside `bytes` are blank space for the parser.
pub(crate) fn blanked_in(file: &ParsedFile, bytes: &Range<usize>) -> usize {
    let blanked = file.blanked_code();
    let before = |end: usize| blanked.partition_point(|code| code.start < end);
    before(bytes.end) - before(bytes.start)
}

/// The tokens starting inside `bytes`; `tokens` are in source order.
pub(crate) fn within<'t, 'a>(tokens: &'t [Token<'a>], bytes: &Range<usize>) -> &'t [Token<'a>] {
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

/// The groups of two or more candidates of one language with the same stream that `reported` accepts, members in
/// source order, without the groups that maximality leaves to an outer one. A rejected group is dropped first, so
/// it never hides the groups inside it.
fn clone_groups<'f, 'a>(
    fragments: &'f [Fragment<'a>],
    stream: Stream,
    reported: impl Fn(&[Fragment], &[usize]) -> bool,
) -> CloneGroups<'f, 'a> {
    let mut by_hash: HashMap<(&str, &Hash), Vec<usize>> = HashMap::new();
    for (index, fragment) in fragments.iter().enumerate() {
        by_hash
            .entry((fragment.language(), fragment.hash(stream)))
            .or_default()
            .push(index);
    }
    let mut groups: Vec<Vec<usize>> = by_hash
        .into_values()
        .filter(|members| members.len() >= 2 && reported(fragments, members))
        .collect();
    groups.sort_unstable();
    let mut group_of = vec![None; fragments.len()];
    for (group, members) in groups.iter().enumerate() {
        for &member in members {
            group_of[member] = Some(group);
        }
    }
    let members = (0..groups.len())
        .filter(|&group| !is_implied(fragments, &groups, &group_of, group))
        .map(|group| groups[group].clone())
        .collect();
    CloneGroups { fragments, members }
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

/// Whether the members lie in the identical bodies of overloads of one name, in one file, whose declarations
/// differ only in `const`: the const and the non-const version of one function, which C++ needs both of.
pub(crate) fn copies_const_overloads(fragments: &[Fragment], members: &[usize]) -> bool {
    let bodies: Vec<usize> = members
        .iter()
        .map(|&member| function_body(fragments, member))
        .collect();
    let first = &fragments[bodies[0]];
    let same_function = |&body: &usize| {
        let fragment = &fragments[body];
        std::ptr::eq(fragment.file, first.file)
            && without_number(&fragment.unit.name) == without_number(&first.unit.name)
            && fragment.exact_hash == first.exact_hash
    };
    if !bodies.iter().all(same_function) {
        return false;
    }
    let Some(declarations) = bodies
        .iter()
        .map(|&body| fragments[body].const_declaration())
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    let mut written: Vec<&str> = declarations.iter().map(|d| d.written.as_str()).collect();
    written.sort_unstable();
    written.dedup();
    written.len() == bodies.len()
        && declarations
            .iter()
            .all(|declaration| declaration.without_const == declarations[0].without_const)
}

/// The outermost candidate around `member` in the same function: the function's body when it is a candidate.
fn function_body(fragments: &[Fragment], member: usize) -> usize {
    let unit = fragments[member].unit;
    ancestors(fragments, member)
        .take_while(|&ancestor| std::ptr::eq(fragments[ancestor].unit, unit))
        .last()
        .unwrap_or(member)
}

fn ancestors<'f>(fragments: &'f [Fragment], index: usize) -> impl Iterator<Item = usize> + 'f {
    std::iter::successors(fragments[index].parent, |&parent| fragments[parent].parent)
}

/// The clone groups found among `fragments`.
struct CloneGroups<'f, 'a> {
    fragments: &'f [Fragment<'a>],
    /// Each group's members (indices into `fragments`), in source order.
    members: Vec<Vec<usize>>,
}

impl CloneGroups<'_, '_> {
    /// One finding per member of each group, valued at the group size, listing the other members. The
    /// discriminator is the stream's hash, numbered (`#1`, ...) when one unit holds several copies.
    fn findings(&self, metric: &dyn Metric, ctx: &Ctx, comparison: Comparison) -> Vec<Finding> {
        let fragments = self.fragments;
        let mut findings = Vec::new();
        for members in &self.members {
            let hash = hex(fragments[members[0]].hash(comparison.stream));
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
                let what = format!("{} of {}; group size", comparison.what, others.join(", "));
                let measured = Measured {
                    location: Location {
                        line: fragment.line,
                        ..fragment.file.location(fragment.unit)
                    },
                    discriminator: &discriminator,
                    what: &what,
                    value: members.len(),
                };
                findings.extend(threshold::finding_at_warn(
                    metric,
                    ctx,
                    measured,
                    comparison.at_warn,
                ));
            }
        }
        findings
    }
}

fn hex(hash: &Hash) -> String {
    let digit = |half: u8| char::from_digit(u32::from(half), 16);
    let halves = hash.iter().flat_map(|byte| [byte >> 4, byte & 15]);
    halves.filter_map(digit).collect()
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
