//! Tests that a change makes weaker: see `pierzu_core::weakened_tests`.

use crate::changed_since::reads_less;
use pierzu_config::Config;
use pierzu_core::{AnalyzedFile, FileTests, Metric, RepoPath, WeakenedTest, Weakening};
use pierzu_lang::language_named;
use pierzu_metrics::TestsWithoutAssertions;
use pierzu_report::NeedsHuman;
use rayon::prelude::*;
use std::cell::OnceCell;
use std::collections::HashMap;

/// Only a file that the change wrote can hold a weaker test, or the place where a test moved; of the others only the
/// names of their tests count. Assertions are those of `tests_without_assertions`, with the names that `config` adds.
pub fn weakened(
    [base, change]: [&[AnalyzedFile]; 2],
    config: &Config,
    is_shown: impl Fn(&RepoPath) -> bool,
) -> Vec<NeedsHuman> {
    let added_assertions = config.assertion_macros(TestsWithoutAssertions.id());
    let tests = |files: &[&AnalyzedFile]| -> Vec<FileTests> {
        let tests = files.par_iter().map(|file| FileTests {
            file: file.path().clone(),
            tests: language_named(file.parsed().language())
                .map(|language| language.test_assertions(file.parsed(), added_assertions))
                .unwrap_or_default(),
        });
        tests.filter(|file| !file.tests.is_empty()).collect()
    };
    let (before, _) = written(base, change);
    let (after, unchanged) = written(change, base);
    let (base_tests, change_tests) = (tests(&before), tests(&after));
    if base_tests.is_empty() || change_tests.is_empty() {
        return Vec::new();
    }
    let elsewhere = test_names(&unchanged);
    let production = OnceCell::new();
    let changes_production_code =
        || *production.get_or_init(|| changes_production_code([&before, &after], [base, change]));
    let found = pierzu_core::weakened_tests(
        [&base_tests, &change_tests],
        &elsewhere.iter().map(String::as_str).collect(),
        changes_production_code,
    );
    let shown = found
        .into_iter()
        .filter(|test| is_shown(test.file) && !reads_less(test.file, [base, change]));
    shown.map(needing_human).collect()
}

fn test_names(files: &[&AnalyzedFile]) -> Vec<String> {
    let names = files.par_iter().flat_map_iter(|file| {
        let language = language_named(file.parsed().language());
        let tests = language.map(|language| language.tests(file.parsed()));
        tests.into_iter().flatten().map(|(_, name)| name)
    });
    names.collect()
}

fn needing_human(test: WeakenedTest) -> NeedsHuman {
    let name = test.name;
    let message = match test.weakening {
        Weakening::FewerAssertions { before, now } => {
            let unit = if before == 1 {
                "assertion"
            } else {
                "assertions"
            };
            format!("test `{name}`: {before} {unit} before, {now} now")
        }
        Weakening::ExpectedValueChanged { before, now } => {
            let (before, now) = (one_line(before), one_line(now));
            format!(
                "test `{name}`: a value in an assertion changed from `{before}` to `{now}`, in the same change as production code"
            )
        }
    };
    NeedsHuman {
        kind: test.weakening.name(),
        file: test.file.as_str().to_owned(),
        line: test.line,
        message,
    }
}

/// The files of `files` that `others` does not have with the same text at their path, then the others.
fn written<'a>(
    files: &'a [AnalyzedFile],
    others: &[AnalyzedFile],
) -> (Vec<&'a AnalyzedFile>, Vec<&'a AnalyzedFile>) {
    files
        .iter()
        .partition(|file| match AnalyzedFile::position(others, file.path()) {
            Some(at) => !others[at].has_same_text(file),
            None => true,
        })
}

/// Whether the written files change production code, white space aside. Production code that moved to another path
/// unchanged is no change.
fn changes_production_code(
    [before, after]: [&[&AnalyzedFile]; 2],
    [base, change]: [&[AnalyzedFile]; 2],
) -> bool {
    let mut moved: HashMap<String, isize> = HashMap::new();
    for file in after {
        let words = production_words(file);
        match AnalyzedFile::position(base, file.path()) {
            Some(at) if words != production_words(&base[at]) => return true,
            Some(_) => {}
            None => *moved.entry(words).or_default() += 1,
        }
    }
    let gone = before
        .iter()
        .filter(|file| AnalyzedFile::position(change, file.path()).is_none());
    for file in gone {
        *moved.entry(production_words(file)).or_default() -= 1;
    }
    moved
        .into_iter()
        .any(|(words, count)| count != 0 && !words.is_empty())
}

/// The words of the file without its test code, joined by one space.
fn production_words(file: &AnalyzedFile) -> String {
    let source = file.parsed().source();
    let code = file.production_code();
    let mut from = code.span().start;
    let mut parts = Vec::new();
    for hole in code.holes() {
        parts.push(&source[from..hole.start]);
        from = hole.end;
    }
    parts.push(&source[from..code.span().end]);
    let words = parts.into_iter().flat_map(str::split_whitespace);
    words.collect::<Vec<_>>().join(" ")
}

/// A literal can span lines; the report has one line per change.
fn one_line(literal: &str) -> String {
    literal.split_whitespace().collect::<Vec<_>>().join(" ")
}
