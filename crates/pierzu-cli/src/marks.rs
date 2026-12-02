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
    let Some(language) = language_named(file.parsed().language()) else {
        return marks;
    };
    for (line, name) in language.tests(file.parsed()) {
        marks.push(mark(MarkKind::Test, line, &name));
    }
    for found in language.lint_suppressions(file.parsed()) {
        marks.push(mark(MarkKind::LintSuppression, found.line, &found.lint));
    }
    let skipped = language.skipped_tests(file.parsed());
    for found in skipped.iter().filter(|found| file.is_test_line(found.line)) {
        marks.push(mark(MarkKind::SkippedTest, found.line, &found.key));
    }
    marks
}
