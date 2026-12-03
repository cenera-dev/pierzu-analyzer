//! Which unit of the base each unit of the change comes from.

use super::similarity::{similarity, similarity_from, words};
use super::unit_text::{self, TextHash};
use crate::finding::FindingKind;
use crate::unit::without_number;
use crate::{AnalyzedFile, Finding, Unit, UnitKind};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

/// A unit of one analysis, by position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct UnitId {
    file: usize,
    unit: usize,
}

/// The units of an analysis by name, to find those that findings are on.
struct UnitIndex<'a> {
    files: &'a [AnalyzedFile],
    by_name: HashMap<(usize, &'a str), usize>,
}

impl<'a> UnitIndex<'a> {
    fn new(files: &'a [AnalyzedFile]) -> Self {
        let mut by_name = HashMap::new();
        for (file, analyzed) in files.iter().enumerate() {
            for (unit, named) in analyzed.units().iter().enumerate() {
                by_name.insert((file, named.name.as_str()), unit);
            }
        }
        Self { files, by_name }
    }

    fn unit_of(&self, finding: &Finding) -> Option<UnitId> {
        let file = AnalyzedFile::position(self.files, finding.file())?;
        let unit = *self.by_name.get(&(file, finding.unit()))?;
        Some(UnitId { file, unit })
    }

    /// How many lines of `unit` are above and below the line of `finding`, which is in it.
    fn lines_around(&self, unit: UnitId, finding: &Finding) -> (usize, usize) {
        let unit = &self.files[unit.file].units()[unit.unit];
        (
            finding.line() - unit.start_line,
            unit.end_line - finding.line(),
        )
    }

    /// The innermost function that a match outside functions is in: some metrics count every match for the file.
    fn function_around(&self, finding: &Finding) -> Option<UnitId> {
        let file = AnalyzedFile::position(self.files, finding.file())?;
        let analyzed = &self.files[file];
        let is_of_file =
            analyzed.file_unit().map(|unit| unit.name.as_str()) == Some(finding.unit());
        if !is_of_file || finding.kind() != FindingKind::Presence {
            return None;
        }
        let units = analyzed.units().iter().enumerate();
        let (unit, _) = units
            .filter(|(_, unit)| unit.kind == UnitKind::Function)
            .filter(|(_, unit)| (unit.start_line..=unit.end_line).contains(&finding.line()))
            .min_by_key(|(_, unit)| unit.bytes.len())?;
        Some(UnitId { file, unit })
    }
}

/// Whether nothing else is on the lines of `unit`: a comment after a function is not in it.
fn has_its_lines_alone(file: &AnalyzedFile, unit: &Unit) -> bool {
    let source = file.parsed().source();
    let before = source.get(..unit.bytes.start).unwrap_or_default();
    let after = source.get(unit.bytes.end..).unwrap_or_default();
    let is_blank = |text: Option<&str>| text.is_none_or(|text| text.trim().is_empty());
    is_blank(before.rsplit('\n').next()) && is_blank(after.split('\n').next())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    SameText(UnitId),
    Changed(UnitId),
    None,
}

/// Of a thousand words, for a function with another name.
const MIN_SIMILARITY: usize = 500;

/// A base unit is the origin of one unit of the change.
pub(super) struct UnitPairs<'a> {
    base: UnitIndex<'a>,
    change: UnitIndex<'a>,
    origins: HashMap<UnitId, Origin>,
    used: HashSet<UnitId>,
    /// The base units that functions without findings come from: no other edited function does.
    claimed: HashSet<UnitId>,
    /// By base unit, the unit of the change with the same text.
    kept: HashMap<UnitId, UnitId>,
    /// The units of the change that get an origin also when their text is not the same; `None` for every unit.
    followed: Option<HashSet<UnitId>>,
}

/// Which units of the change get an origin also when their text is not the same.
pub(super) enum Followed<'f> {
    WithFindings(&'f [Finding]),
    Every,
}

/// The units of a file that differs from its origin, with what they are matched by.
struct OpenFile<'a> {
    analyzed: &'a AnalyzedFile,
    file: usize,
    origin: Option<usize>,
    hashes: Vec<TextHash>,
    names: Vec<&'a str>,
}

impl<'a> UnitPairs<'a> {
    pub(super) fn new(
        base: &'a [AnalyzedFile],
        change: &'a [AnalyzedFile],
        files: &[Option<usize>],
        followed: Followed,
    ) -> Self {
        let change = UnitIndex::new(change);
        let followed = match followed {
            Followed::WithFindings(findings) => Some(
                findings
                    .iter()
                    .filter_map(|one| change.unit_of(one))
                    .collect(),
            ),
            Followed::Every => None,
        };
        let mut pairs = Self {
            base: UnitIndex::new(base),
            followed,
            change,
            origins: HashMap::new(),
            used: HashSet::new(),
            claimed: HashSet::new(),
            kept: HashMap::new(),
        };
        let (open, untouched) = pairs.pair_equal_files(files);
        if open.is_empty() {
            return pairs;
        }
        let before: BTreeMap<usize, OpenFile> = (0..base.len())
            .filter(|file| !untouched.contains(file))
            .map(|file| (file, OpenFile::new(&base[file], file, None)))
            .collect();
        let with_origin: Vec<(&OpenFile, &OpenFile)> = open
            .iter()
            .filter_map(|file| Some((file, before.get(&file.origin?)?)))
            .collect();
        for &(file, origin) in &with_origin {
            pairs.pair_in_file(file, origin);
        }
        pairs.pair_moved(&open, &before);
        for &(file, origin) in &with_origin {
            pairs.pair_renamed(file, origin);
        }
        pairs
    }

    /// Gives the other files, and the base files that are equal to one of the change.
    fn pair_equal_files(&mut self, files: &[Option<usize>]) -> (Vec<OpenFile<'a>>, HashSet<usize>) {
        let (base, change) = (self.base.files, self.change.files);
        let mut open = Vec::new();
        let mut untouched = HashSet::new();
        for (file, &origin) in files.iter().enumerate() {
            match origin.filter(|&origin| are_equal(&base[origin], &change[file])) {
                Some(origin) => {
                    untouched.insert(origin);
                    self.pair_all(&change[file], file, origin);
                }
                None => open.push(OpenFile::new(&change[file], file, origin)),
            }
        }
        (open, untouched)
    }

    pub(super) fn origin(&self, unit: UnitId) -> Origin {
        self.origins.get(&unit).copied().unwrap_or(Origin::None)
    }

    /// Whether the unit at those positions of the change comes from one of the base.
    pub(super) fn has_origin(&self, file: usize, unit: usize) -> bool {
        self.origins.contains_key(&UnitId { file, unit })
    }

    pub(super) fn base_unit(&self, finding: &Finding) -> Option<UnitId> {
        self.base.unit_of(finding)
    }

    pub(super) fn change_unit(&self, finding: &Finding) -> Option<UnitId> {
        self.change.unit_of(finding)
    }

    /// Whether a finding of the base is in a function that the change has with the same text.
    pub(super) fn is_in_kept_function(&self, finding: &Finding) -> bool {
        let Some(from) = self.base.function_around(finding) else {
            return false;
        };
        let lines = self.base.lines_around(from, finding);
        let kept = self.kept.get(&from);
        kept.is_some_and(|&unit| self.is_inside_both(from, unit, lines))
    }

    /// Whether a finding of the change is in a function that the base has with the same text.
    pub(super) fn is_in_old_function(&self, finding: &Finding) -> bool {
        let Some(unit) = self.change.function_around(finding) else {
            return false;
        };
        let Origin::SameText(from) = self.origin(unit) else {
            return false;
        };
        self.is_inside_both(from, unit, self.change.lines_around(unit, finding))
    }

    /// Whether a match is in a function on both sides, or else it would count on one side only. It is when it is between the
    /// first and the last line of two functions with the same lines, or when nothing else is on those.
    fn is_inside_both(&self, from: UnitId, unit: UnitId, (above, below): (usize, usize)) -> bool {
        let of = |index: &UnitIndex<'a>, id: UnitId| {
            let file = &index.files[id.file];
            let unit = &file.units()[id.unit];
            (
                unit.end_line - unit.start_line,
                has_its_lines_alone(file, unit),
            )
        };
        let (before, after) = (of(&self.base, from), of(&self.change, unit));
        (above > 0 && below > 0 && before.0 == after.0) || (before.1 && after.1)
    }

    fn pair_all(&mut self, change: &AnalyzedFile, file: usize, origin: usize) {
        for unit in 0..change.units().len() {
            let from = UnitId { file: origin, unit };
            self.set_same_text(UnitId { file, unit }, from);
        }
    }

    fn set_same_text(&mut self, unit: UnitId, from: UnitId) {
        self.origins.insert(unit, Origin::SameText(from));
        self.used.insert(from);
        self.kept.insert(from, unit);
    }

    fn pair_in_file(&mut self, file: &OpenFile, origin: &OpenFile) {
        let mut same: HashMap<(&str, TextHash), Vec<UnitId>> = HashMap::new();
        for from in origin.ids().rev() {
            let key = (origin.name(from), origin.hash(from));
            same.entry(key).or_default().push(from);
        }
        for id in file.ids() {
            let key = (file.name(id), file.hash(id));
            if let Some(from) = same.get_mut(&key).and_then(Vec::pop) {
                self.set_same_text(id, from);
            }
        }
        self.pair_by_text(file, &mut self.unused_by_text([origin].into_iter()));
        self.pair_by_name(file, origin);
    }

    /// Functions with the same name, such as overloads, are told apart by what is before their body, then by their words,
    /// then by their order.
    fn pair_by_name(&mut self, file: &OpenFile, origin: &OpenFile) {
        let open = self.open_units(file);
        let unused = self.unused_units(origin);
        let pairs = most_like(&open, &unused, 0, |unit, from| unit.name == from.name);
        self.set_changed(pairs);
    }

    /// A function is renamed when the file it comes from has a similar one whose name is gone, or is there fewer times.
    fn pair_renamed(&mut self, file: &OpenFile, origin: &OpenFile) {
        let count = |file: &OpenFile, name: &str| {
            let names = file.names.iter();
            names.filter(|other| **other == name).count()
        };
        let open = self.open_units(file);
        let mut gone = self.unused_units(origin);
        gone.retain(|unit| count(file, unit.name) < count(origin, unit.name));
        let pairs = most_like(&open, &gone, MIN_SIMILARITY, |_, _| true);
        self.set_changed(pairs);
    }

    fn open_units<'f>(&self, file: &'f OpenFile) -> Vec<Compared<'f>> {
        file.ids()
            .filter(|id| !self.origins.contains_key(id))
            .map(|id| file.compared(id))
            .collect()
    }

    fn unused_units<'f>(&self, origin: &'f OpenFile) -> Vec<Compared<'f>> {
        origin
            .ids()
            .filter(|&from| !self.is_taken(from))
            .map(|from| origin.compared(from))
            .collect()
    }

    /// Of the pairs that a unit is in, the first one counts. A unit without findings needs no origin: a moved one with the
    /// same text can still come from there, as when a function moves and leaves a call behind.
    fn set_changed(&mut self, pairs: Vec<(UnitId, UnitId)>) {
        let mut paired = HashSet::new();
        for (id, from) in pairs {
            if self.is_taken(from) || !paired.insert(id) {
                continue;
            }
            if self
                .followed
                .as_ref()
                .is_none_or(|followed| followed.contains(&id))
            {
                self.origins.insert(id, Origin::Changed(from));
                self.used.insert(from);
            } else {
                self.claimed.insert(from);
            }
        }
    }

    fn is_taken(&self, from: UnitId) -> bool {
        self.used.contains(&from) || self.claimed.contains(&from)
    }

    fn pair_moved(&mut self, open: &[OpenFile], before: &BTreeMap<usize, OpenFile>) {
        let mut unused = self.unused_by_text(before.values());
        for file in open {
            self.pair_by_text(file, &mut unused);
        }
    }

    /// Those of `files` that are not yet an origin, the first one at the end.
    fn unused_by_text<'f, 't: 'f>(
        &self,
        files: impl Iterator<Item = &'f OpenFile<'t>>,
    ) -> HashMap<TextHash, Vec<UnitId>> {
        let mut unused: HashMap<TextHash, Vec<UnitId>> = HashMap::new();
        for file in files {
            for id in file.ids().filter(|id| !self.used.contains(id)) {
                unused.entry(file.hash(id)).or_default().push(id);
            }
        }
        for ids in unused.values_mut() {
            ids.reverse();
        }
        unused
    }

    fn pair_by_text(&mut self, file: &OpenFile, unused: &mut HashMap<TextHash, Vec<UnitId>>) {
        for id in file.ids() {
            if self.origins.contains_key(&id) {
                continue;
            }
            if let Some(from) = unused.get_mut(&file.hash(id)).and_then(Vec::pop) {
                self.set_same_text(id, from);
            }
        }
    }
}

impl<'a> OpenFile<'a> {
    fn new(analyzed: &'a AnalyzedFile, file: usize, origin: Option<usize>) -> Self {
        let names = analyzed
            .units()
            .iter()
            .map(|unit| local_name(analyzed, unit))
            .collect();
        Self {
            analyzed,
            file,
            origin,
            hashes: unit_text::hashes(analyzed),
            names,
        }
    }

    fn ids(&self) -> impl DoubleEndedIterator<Item = UnitId> + use<> {
        let file = self.file;
        (0..self.names.len()).map(move |unit| UnitId { file, unit })
    }

    fn hash(&self, id: UnitId) -> TextHash {
        self.hashes[id.unit]
    }

    fn name(&self, id: UnitId) -> &'a str {
        self.names[id.unit]
    }

    fn compared(&self, id: UnitId) -> Compared<'a> {
        let unit = &self.analyzed.units()[id.unit];
        let body = self.analyzed.node(unit).child_by_field_name("body");
        let body = body.map_or(unit.bytes.end, |body| body.start_byte());
        let source = self.analyzed.parsed().source();
        let text = |bytes: Range<usize>| source.get(bytes).unwrap_or_default();
        let name = self.name(id);
        let before = self.names.iter().take(id.unit);
        Compared {
            id,
            name,
            position: before.filter(|other| **other == name).count(),
            header: words(text(unit.node_bytes.start..body)),
            words: words(text(unit.bytes.clone())),
        }
    }
}

/// The pairs of units that `may_be` the same, the most alike first and then those in the same place.
fn most_like(
    open: &[Compared],
    unused: &[Compared],
    min_likeness: usize,
    may_be: impl Fn(&Compared, &Compared) -> bool,
) -> Vec<(UnitId, UnitId)> {
    let mut pairs = Vec::new();
    for unit in open {
        for from in unused.iter().filter(|from| may_be(unit, from)) {
            if let Some(likeness) = similarity_from(min_likeness, &from.words, &unit.words) {
                let header = similarity(&from.header, &unit.header);
                let distance = unit.position.abs_diff(from.position);
                let order = (Reverse(header), Reverse(likeness), distance);
                pairs.push((order, unit.id, from.id));
            }
        }
    }
    pairs.sort_unstable();
    pairs.into_iter().map(|(_, id, from)| (id, from)).collect()
}

/// A unit as it is compared with others that can be the same one.
struct Compared<'a> {
    id: UnitId,
    name: &'a str,
    /// Among those with its name.
    position: usize,
    /// The words before its body, without attributes: an overload is told apart by them.
    header: Vec<u64>,
    words: Vec<u64>,
}

/// Git stores many files with other line ends than those of the working tree.
fn are_equal(base: &AnalyzedFile, change: &AnalyzedFile) -> bool {
    base.has_same_text(change) && base.units().len() == change.units().len()
}

/// The name of `unit` without that of its file, so that a renamed file does not rename its units, and without the number
/// of a repeated name, which says only its position. The file itself has the empty name.
pub(super) fn local_name<'a>(file: &'a AnalyzedFile, unit: &'a Unit) -> &'a str {
    if unit.kind == UnitKind::File {
        return "";
    }
    let name = file
        .file_unit()
        .and_then(|file_unit| unit.name.strip_prefix(&file_unit.name))
        .and_then(|name| name.strip_prefix("::"))
        .unwrap_or(&unit.name);
    without_number(name)
}
