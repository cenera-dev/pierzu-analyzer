use crate::{
    CodeRegion, LintSuppression, Location, ParsedFile, RepoPath, SkippedTest, SuppressionComment,
    Unit, UnitKind, mark_test_units,
};
use std::ops::{Range, RangeInclusive};
use tree_sitter::Node;

/// A parsed file ready for the engine: its repository path (what findings report), its units and its test code.
#[derive(Debug)]
pub struct AnalyzedFile {
    path: RepoPath,
    parsed: ParsedFile,
    units: Vec<Unit>,
    test_ranges: Vec<Range<usize>>,
    test_lines: Vec<RangeInclusive<usize>>,
    is_test_file: bool,
    suppression_comments: Vec<SuppressionComment>,
    lint_suppressions: Vec<LintSuppression>,
    skipped_tests: Vec<SkippedTest>,
}

impl AnalyzedFile {
    /// `units` must have been extracted from `parsed`, in source order.
    pub fn new(path: RepoPath, parsed: ParsedFile, units: Vec<Unit>) -> Self {
        Self {
            path,
            parsed,
            units,
            test_ranges: Vec::new(),
            test_lines: Vec::new(),
            is_test_file: false,
            suppression_comments: Vec::new(),
            lint_suppressions: Vec::new(),
            skipped_tests: Vec::new(),
        }
    }

    /// The byte ranges of the file's test code, which must not overlap; the units inside them become test units.
    pub fn with_test_ranges(mut self, mut ranges: Vec<Range<usize>>) -> Self {
        ranges.sort_unstable_by_key(|range| range.start);
        mark_test_units(&mut self.units, &ranges);
        self.test_lines = line_spans(self.parsed.source(), &ranges);
        self.test_ranges = ranges;
        self
    }

    pub fn with_test_file(mut self, is_test_file: bool) -> Self {
        self.is_test_file = is_test_file;
        self
    }

    /// A test file by its path alone, see `Language::is_test_file`.
    pub fn is_test_file(&self) -> bool {
        self.is_test_file
    }

    /// The file's `pierzu-ignore` comments, in source order.
    pub fn with_suppression_comments(mut self, comments: Vec<SuppressionComment>) -> Self {
        self.suppression_comments = comments;
        self
    }

    pub fn suppression_comments(&self) -> &[SuppressionComment] {
        &self.suppression_comments
    }

    /// Every lint that the file switches off, in source order.
    pub fn with_lint_suppressions(mut self, found: Vec<LintSuppression>) -> Self {
        self.lint_suppressions = found;
        self
    }

    pub fn lint_suppressions(&self) -> &[LintSuppression] {
        &self.lint_suppressions
    }

    /// The skipped tests in test code, in source order; after [`with_test_ranges`](Self::with_test_ranges), which tells
    /// where test code is.
    pub fn with_skipped_tests(mut self, found: Vec<SkippedTest>) -> Self {
        let in_test_code = found
            .into_iter()
            .filter(|skipped| self.is_test_line(skipped.line));
        self.skipped_tests = in_test_code.collect();
        self
    }

    pub fn skipped_tests(&self) -> &[SkippedTest] {
        &self.skipped_tests
    }

    /// The index of the file at `path` in `files`, which must be sorted by path (as loaded).
    pub fn position(files: &[AnalyzedFile], path: &RepoPath) -> Option<usize> {
        files.binary_search_by(|file| file.path().cmp(path)).ok()
    }

    pub fn path(&self) -> &RepoPath {
        &self.path
    }

    pub fn parsed(&self) -> &ParsedFile {
        &self.parsed
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// Sorted by start.
    pub fn test_ranges(&self) -> &[Range<usize>] {
        &self.test_ranges
    }

    pub fn has_test_code(&self) -> bool {
        !self.test_ranges.is_empty()
    }

    /// Whether test code covers `line` (1-based), even in part: a line where production code ends and a test
    /// starts counts as test code.
    pub fn is_test_line(&self, line: usize) -> bool {
        // Disjoint ranges sorted by start also have sorted ends, so the last span starting by `line` is the only
        // one that can reach it.
        let starting = self
            .test_lines
            .partition_point(|lines| *lines.start() <= line);
        starting > 0 && self.test_lines[starting - 1].contains(&line)
    }

    /// Unit names are unique within a file.
    pub fn unit_named(&self, name: &str) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.name == name)
    }

    pub fn file_unit(&self) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.kind == UnitKind::File)
    }

    /// The syntax node `unit` was extracted from. A file unit is always the root: a function filling the whole
    /// file has the root's byte range too, so bytes alone can't tell them apart.
    pub fn node(&self, unit: &Unit) -> Node<'_> {
        let root = self.parsed.tree().root_node();
        match unit.kind {
            UnitKind::File => root,
            UnitKind::Function => root
                .descendant_for_byte_range(unit.node_bytes.start, unit.node_bytes.end)
                .unwrap_or(root),
        }
    }

    /// The bytes that belong to `unit`: its span without the functions nested in it. The file unit has only
    /// what is outside every function and outside test code.
    pub fn code_of(&self, unit: &Unit) -> CodeRegion {
        let from = self
            .units
            .partition_point(|other| other.bytes.start < unit.bytes.start);
        let mut covered = unit.bytes.start;
        let nested = self.units[from..]
            .iter()
            .take_while(|other| other.bytes.start < unit.bytes.end)
            .filter(|other| {
                other.kind == UnitKind::Function
                    && other.bytes != unit.bytes
                    && other.bytes.end <= unit.bytes.end
            })
            .filter(|other| {
                let outermost = other.bytes.start >= covered;
                covered = covered.max(other.bytes.end);
                outermost
            })
            .map(|other| other.bytes.clone());
        let tests = match unit.kind {
            UnitKind::File => &self.test_ranges[..],
            UnitKind::Function => &[],
        };
        CodeRegion::new(unit.bytes.clone(), nested.chain(tests.iter().cloned()))
    }

    /// Whether the two have the same text apart from line ends: Git stores many files with other line ends than those of
    /// the working tree.
    pub fn has_same_text(&self, other: &AnalyzedFile) -> bool {
        let (one, two) = (self.parsed.source(), other.parsed.source());
        one == two || one.lines().eq(two.lines())
    }

    /// The whole file without its test code.
    pub fn production_code(&self) -> CodeRegion {
        CodeRegion::new(
            0..self.parsed.source().len(),
            self.test_ranges.iter().cloned(),
        )
    }

    /// The index in [`units`](Self::units) of the function nested deepest around `bytes`. Units are in source
    /// order, so it is the last one that starts by `bytes` and contains them.
    pub fn innermost_function(&self, bytes: &Range<usize>) -> Option<usize> {
        let before = self
            .units
            .partition_point(|unit| unit.bytes.start <= bytes.start);
        (0..before).rev().find(|&index| {
            let unit = &self.units[index];
            unit.kind == UnitKind::Function && bytes.end <= unit.bytes.end
        })
    }

    /// Whether a metric that leaves test code out may measure `unit`: not test code, and no parse error inside
    /// it (a file unit contains every error of its file). Cross-file metrics apply it themselves.
    pub fn is_measurable(&self, unit: &Unit) -> bool {
        !unit.is_test && self.is_readable(unit)
    }

    /// No parse error inside `unit`.
    pub fn is_readable(&self, unit: &Unit) -> bool {
        self.parsed
            .first_unaccepted_error(self.node(unit))
            .is_none()
    }

    /// Where a finding on `unit` points: its name line.
    pub fn location(&self, unit: &Unit) -> Location {
        Location {
            unit: unit.name.clone(),
            file: self.path.clone(),
            line: unit.name_line,
        }
    }
}

/// The 1-based lines each of `ranges` (sorted and disjoint) touches.
fn line_spans(source: &str, ranges: &[Range<usize>]) -> Vec<RangeInclusive<usize>> {
    let bytes = source.as_bytes();
    let newlines = |from: usize, to: usize| {
        let end = to.min(bytes.len());
        bytes[from.min(end)..end]
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count()
    };
    let mut at = 0;
    let mut line = 1;
    ranges
        .iter()
        .map(|range| {
            let first = line + newlines(at, range.start);
            let last_byte = range.end.saturating_sub(1).max(range.start);
            line = first + newlines(range.start, last_byte);
            at = last_byte;
            first..=line
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_spans_the_lines_of_its_first_and_last_byte() {
        let source = "a\nb\nc\n";
        assert_eq!(
            line_spans(source, &[0..2, 2..4, 4..6]),
            [1..=1, 2..=2, 3..=3]
        );
        assert_eq!(line_spans(source, &[0..6, 6..6]), [1..=3, 4..=4]);
        assert_eq!(line_spans(source, &[1..3, 3..5]), [1..=2, 2..=3]);
        assert_eq!(line_spans("", &[0..0, 0..0]), [1..=1, 1..=1]);
    }
}
