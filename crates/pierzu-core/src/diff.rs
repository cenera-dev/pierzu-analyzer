//! A change's size, as diff metrics read it.

/// The files a change touches that count for its size, with their changed lines. Files left out of the size
/// (lock files, generated or binary files, fixtures) are not here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diff {
    pub files: Vec<DiffFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffFile {
    /// Relative to the repository root.
    pub path: String,
    pub added: usize,
    pub deleted: usize,
}

impl Diff {
    pub fn changed_lines(&self) -> usize {
        self.files
            .iter()
            .map(|file| file.added + file.deleted)
            .sum()
    }
}
