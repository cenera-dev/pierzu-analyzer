//! What each language finds that a change can use to hide problems: see `pierzu_core::needs_human`.

use pierzu_core::{AnalyzedFile, Mark, MarkKind};
use pierzu_lang::language_named;

pub fn marks(files: &[AnalyzedFile]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for file in files {
        // A key can span lines, and its line ends and indentation are not what it says.
        let mark = |kind, line, key: &str| Mark {
            kind,
            file: file.path().clone(),
            line,
            key: key.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        for comment in file.suppression_comments() {
            marks.push(mark(
                MarkKind::SuppressionComment,
                comment.line,
                &comment.text,
            ));
        }
        let Some(language) = language_named(file.parsed().language()) else {
            continue;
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
    }
    marks
}
