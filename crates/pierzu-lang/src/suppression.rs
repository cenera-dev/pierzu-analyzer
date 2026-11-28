//! Lint suppressions, as each language finds them (spec EH-02).

/// One lint, warning or check that the code switches off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintSuppression {
    /// 1-based line of the attribute, pragma or comment.
    pub line: usize,
    /// The lint switched off (`dead_code`, `4996`, `-Wshadow`), or the marker when it names none (`NOLINT`).
    pub lint: String,
    pub kind: SuppressionKind,
}

/// How much a suppression hides, as its language rates it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressionKind {
    /// Off for a whole crate (Rust: an inner attribute at a crate root).
    CrateWide,
    /// A check that finds real problems: unused or dead code, a linter's or the compiler's warnings.
    Problem,
    /// Any other lint (naming, documentation...).
    Other,
}
