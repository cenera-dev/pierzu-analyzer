//! Tests that a change makes weaker while their name stays: fewer assertions, or another expected value in the same
//! change as the code under test.

use crate::RepoPath;
use std::collections::{HashMap, HashSet};

/// One assertion of a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assertion {
    /// 1-based.
    pub line: usize,
    /// The literals of what it checks, in source order: not those of its message.
    pub literals: Vec<String>,
    /// Its text with each of those literals replaced, white space aside. Two assertions compare their literals only when
    /// it is the same: else the change put another assertion there.
    pub without_literals: String,
}

/// A test with its assertions in source order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestAssertions {
    /// As the gate counts tests: `one`, `TEST(Math, Adds)`.
    pub name: String,
    /// 1-based.
    pub line: usize,
    /// Its words, attributes included, without white space and comments: what tells whether the change changed the
    /// test itself.
    pub code: String,
    pub assertions: Vec<Assertion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTests {
    pub file: RepoPath,
    pub tests: Vec<TestAssertions>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weakening<'a> {
    FewerAssertions { before: usize, now: usize },
    ExpectedValueChanged { before: &'a str, now: &'a str },
}

impl Weakening<'_> {
    pub fn name(self) -> &'static str {
        match self {
            Self::FewerAssertions { .. } => "fewer_assertions",
            Self::ExpectedValueChanged { .. } => "expected_value_changed",
        }
    }
}

/// A test of the change, at its line or at the line of its first changed assertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeakenedTest<'a> {
    pub file: &'a RepoPath,
    /// 1-based.
    pub line: usize,
    pub name: &'a str,
    pub weakening: Weakening<'a>,
}

/// The tests of `change` that have fewer assertions than in `base`, and, when `production_code_changed`, those with as
/// many assertions where a literal of an assertion with the same other text changed. Fewer assertions count only in a
/// test whose own code changed: not those that it loses through a changed helper. A test is paired by its name when the
/// name is once on each side, else when it is once in the same file on each side: a moved test keeps its pair, a renamed
/// one has none. `base` and `change` are the files that the change wrote; `elsewhere` names the tests of the other files,
/// so such a name is not once. `production_code_changed` is asked only when it matters.
pub fn weakened_tests<'a>(
    [base, change]: [&'a [FileTests]; 2],
    elsewhere: &HashSet<&str>,
    production_code_changed: impl Fn() -> bool,
) -> Vec<WeakenedTest<'a>> {
    let (before, after) = (by_name(base), by_name(change));
    let mut found = Vec::new();
    for file in change {
        for test in &file.tests {
            let is_not_elsewhere = !elsewhere.contains(test.name.as_str());
            let Some(old) = partner([&before, &after], &file.file, &test.name, is_not_elsewhere)
            else {
                continue;
            };
            found.extend(weakening(old, test, &production_code_changed).map(
                |(line, weakening)| WeakenedTest {
                    file: &file.file,
                    line,
                    name: &test.name,
                    weakening,
                },
            ));
        }
    }
    found
}

type ByName<'a> = HashMap<&'a str, Vec<(&'a RepoPath, &'a TestAssertions)>>;

fn by_name(files: &[FileTests]) -> ByName<'_> {
    let mut by_name = ByName::new();
    for file in files {
        for test in &file.tests {
            by_name
                .entry(test.name.as_str())
                .or_default()
                .push((&file.file, test));
        }
    }
    by_name
}

fn partner<'a>(
    [before, after]: [&ByName<'a>; 2],
    file: &RepoPath,
    name: &str,
    is_not_elsewhere: bool,
) -> Option<&'a TestAssertions> {
    let (old, new) = (before.get(name)?, after.get(name)?);
    if let ([(_, test)], [_]) = (&old[..], &new[..])
        && is_not_elsewhere
    {
        return Some(test);
    }
    only_one_in(new, file).and(only_one_in(old, file))
}

fn only_one_in<'a>(
    tests: &[(&RepoPath, &'a TestAssertions)],
    file: &RepoPath,
) -> Option<&'a TestAssertions> {
    let mut in_file = tests.iter().filter(|(path, _)| *path == file);
    let first = in_file.next();
    first
        .filter(|_| in_file.next().is_none())
        .map(|(_, test)| *test)
}

fn weakening<'a>(
    old: &'a TestAssertions,
    new: &'a TestAssertions,
    production_code_changed: &impl Fn() -> bool,
) -> Option<(usize, Weakening<'a>)> {
    let (before, now) = (old.assertions.len(), new.assertions.len());
    if now < before && old.code != new.code {
        return Some((new.line, Weakening::FewerAssertions { before, now }));
    }
    if now != before || !production_code_changed() {
        return None;
    }
    old.assertions
        .iter()
        .zip(&new.assertions)
        .filter(|(old, new)| old.without_literals == new.without_literals)
        .find_map(|(old, new)| {
            let mut literals = old.literals.iter().zip(&new.literals);
            let (before, now) = literals.find(|(before, now)| before != now)?;
            Some((new.line, Weakening::ExpectedValueChanged { before, now }))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each assertion is `check(literals...)`; the code of the test is its assertions.
    fn test(name: &str, assertions: &[&[&str]]) -> TestAssertions {
        let code = format!("{name} {assertions:?}");
        let assertions = assertions.iter().enumerate();
        TestAssertions {
            name: name.to_owned(),
            line: 1,
            code,
            assertions: assertions
                .map(|(index, literals)| {
                    let placeholders = vec!["_"; literals.len()].join(", ");
                    Assertion {
                        line: index + 2,
                        literals: literals.iter().map(|one| (*one).to_owned()).collect(),
                        without_literals: format!("check({placeholders})"),
                    }
                })
                .collect(),
        }
    }

    fn file(path: &str, tests: Vec<TestAssertions>) -> FileTests {
        FileTests {
            file: RepoPath::new(path).unwrap(),
            tests,
        }
    }

    fn found(
        base: &[FileTests],
        change: &[FileTests],
        production_code_changed: bool,
    ) -> Vec<String> {
        let none = HashSet::new();
        let found = weakened_tests([base, change], &none, || production_code_changed).into_iter();
        found
            .map(|test| {
                let (before, now) = match test.weakening {
                    Weakening::FewerAssertions { before, now } => {
                        (before.to_string(), now.to_string())
                    }
                    Weakening::ExpectedValueChanged { before, now } => {
                        (before.to_owned(), now.to_owned())
                    }
                };
                format!(
                    "{}:{} {} {before} -> {now}",
                    test.file, test.line, test.name
                )
            })
            .collect()
    }

    const NONE: [&str; 0] = [];

    #[test]
    fn fewer_assertions_are_found_and_more_are_not() {
        let base = [file("a.rs", vec![test("sums", &[&["1"], &["2"]])])];
        let fewer = [file("a.rs", vec![test("sums", &[&["1"]])])];
        assert_eq!(found(&base, &fewer, false), ["a.rs:1 sums 2 -> 1"]);
        let more = [file("a.rs", vec![test("sums", &[&["1"], &["3"], &["4"]])])];
        assert_eq!(found(&base, &more, true), NONE);
        let renamed = [file("a.rs", vec![test("adds", &[])])];
        assert_eq!(found(&base, &renamed, true), NONE);
        let moved = [file("b.rs", vec![test("sums", &[])])];
        assert_eq!(found(&base, &moved, false), ["b.rs:1 sums 2 -> 0"]);
    }

    #[test]
    fn a_test_whose_own_code_did_not_change_is_not_weaker() {
        let base = [file("a.rs", vec![test("sums", &[&["1"], &["2"]])])];
        let with_the_code_of_the_base = |assertions: &[&[&str]]| {
            let mut test = test("sums", assertions);
            test.code = base[0].tests[0].code.clone();
            [file("a.rs", vec![test])]
        };
        let through_a_changed_helper = with_the_code_of_the_base(&[&["1"]]);
        assert_eq!(found(&base, &through_a_changed_helper, true), NONE);
        let other_value_in_the_same_words = with_the_code_of_the_base(&[&["1"], &["\"a b\""]]);
        assert_eq!(
            found(&base, &other_value_in_the_same_words, true),
            ["a.rs:3 sums 2 -> \"a b\""],
            "a value is compared as written"
        );
    }

    #[test]
    fn a_changed_literal_counts_only_with_production_code_changed() {
        let base = [file(
            "a.rs",
            vec![test("sums", &[&["x"], &["42", "\"a\""]])],
        )];
        let change = [file(
            "a.rs",
            vec![test("sums", &[&["x"], &["42", "\"b\""]])],
        )];
        assert_eq!(found(&base, &change, false), NONE);
        assert_eq!(found(&base, &change, true), ["a.rs:3 sums \"a\" -> \"b\""]);
        let replaced = [file("a.rs", vec![test("sums", &[&["x"], &["42"]])])];
        assert_eq!(found(&base, &replaced, true), NONE);
    }

    #[test]
    fn another_assertion_in_the_same_place_is_not_a_changed_value() {
        let base = [file("a.rs", vec![test("sums", &[&["1"]])])];
        let mut other = test("sums", &[&["2"]]);
        other.assertions[0].without_literals = "verify(_)".to_owned();
        assert_eq!(found(&base, &[file("a.rs", vec![other])], true), NONE);
    }

    #[test]
    fn a_name_found_more_than_once_pairs_only_in_its_file() {
        let base = [
            file("a.rs", vec![test("works", &[&[], &[]])]),
            file("b.rs", vec![test("works", &[&[]])]),
        ];
        let change = [
            file("a.rs", vec![test("works", &[&[]])]),
            file("b.rs", vec![test("works", &[&[]])]),
        ];
        assert_eq!(found(&base, &change, false), ["a.rs:1 works 2 -> 1"]);
        let twice = [file("a.rs", vec![test("works", &[]), test("works", &[])])];
        assert_eq!(found(&base, &twice, false), NONE);
        let moved_beside_a_namesake = [
            file("b.rs", vec![test("works", &[&[]])]),
            file("c.rs", vec![test("works", &[])]),
        ];
        assert_eq!(found(&base, &moved_beside_a_namesake, false), NONE);
    }

    #[test]
    fn a_name_in_a_file_that_the_change_did_not_write_pairs_only_in_its_file() {
        let base = [file("a.rs", vec![test("works", &[&[]])])];
        let moved = [file("c.rs", vec![test("works", &[])])];
        let elsewhere = HashSet::from(["works"]);
        let found = weakened_tests([&base, &moved], &elsewhere, || false);
        assert!(found.is_empty());
        let stays = [file("a.rs", vec![test("works", &[])])];
        assert_eq!(
            weakened_tests([&base, &stays], &elsewhere, || false).len(),
            1
        );
    }
}
