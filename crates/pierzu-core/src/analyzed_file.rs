use crate::{Location, ParsedFile, RepoPath, Unit, UnitKind};
use tree_sitter::Node;

/// A parsed file ready for the engine: its repository path (what findings report) and its units.
#[derive(Debug)]
pub struct AnalyzedFile {
    path: RepoPath,
    parsed: ParsedFile,
    units: Vec<Unit>,
}

impl AnalyzedFile {
    /// `units` must have been extracted from `parsed`, in source order.
    pub fn new(path: RepoPath, parsed: ParsedFile, units: Vec<Unit>) -> Self {
        Self {
            path,
            parsed,
            units,
        }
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

    /// Whether metrics may measure `unit`: not test code, and no parse error inside it (a file unit contains
    /// every error of its file). The engine applies this to per-unit and per-file metrics; cross-file metrics
    /// apply it themselves.
    pub fn is_measurable(&self, unit: &Unit) -> bool {
        !is_test_code(unit)
            && self
                .parsed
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

/// The seam for test-code exclusion: units do not say yet whether they are test code, so nothing is excluded.
fn is_test_code(_unit: &Unit) -> bool {
    false
}
