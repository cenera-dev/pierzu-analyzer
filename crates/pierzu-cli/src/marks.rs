//! What each language finds that a change can use to hide problems: see `pierzu_core::needs_human`.

use pierzu_core::{AnalyzedFile, Mark, MarkKind};
use pierzu_lang::language_named;
use rayon::prelude::*;

pub fn marks(files: &[AnalyzedFile]) -> Vec<Mark> {
    files.par_iter().flat_map_iter(marks_of).collect()
}

fn marks_of(file: &AnalyzedFile) -> Vec<Mark> {
    // A key can span lines, and its line ends and indentation are not what it says.
    let mark = |kind, line, key: &str| Mark {
        kind,
        file: file.path().clone(),
        line,
        key: key.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    let mut marks: Vec<Mark> = file
        .suppression_comments()
        .iter()
        .map(|comment| mark(MarkKind::SuppressionComment, comment.line, &comment.text))
        .collect();
    for found in file.lint_suppressions() {
        marks.push(mark(MarkKind::LintSuppression, found.line, &found.lint));
    }
    for found in file.skipped_tests() {
        marks.push(mark(MarkKind::SkippedTest, found.line, &found.key));
    }
    if let Some(language) = language_named(file.parsed().language()) {
        for (line, name) in language.tests(file.parsed()) {
            marks.push(mark(MarkKind::Test, line, &name));
        }
    }
    marks
}
