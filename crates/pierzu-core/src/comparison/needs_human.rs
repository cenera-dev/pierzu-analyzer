//! Changes that a person has to look at, because they can hide problems instead of fixing them.

use crate::RepoPath;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkKind {
    /// A `pierzu-ignore` comment.
    SuppressionComment,
    /// A lint, warning or check switched off.
    LintSuppression,
    SkippedTest,
    /// A test function, by name.
    Test,
}

impl MarkKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::SuppressionComment => "pierzu_ignore",
            Self::LintSuppression => "lint_suppression",
            Self::SkippedTest => "skipped_test",
            Self::Test => "removed_test",
        }
    }
}

/// Something in the code that a change must not add, or for tests remove, without a person seeing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub kind: MarkKind,
    pub file: RepoPath,
    /// 1-based.
    pub line: usize,
    /// What tells it apart: the text of the comment, the lint, the skipped test or the name of the test.
    pub key: String,
}

/// The marks of `change` whose text the project has more often than `base`, in the files that have more of it; and the
/// tests of `base` that are gone, when there are fewer tests. Moving one changes no count, so it is never reported.
///
/// What `is_shown` accepts comes first among those that could be reported, because only those are reported.
pub fn needs_human<'a>(
    base: &'a [Mark],
    change: &'a [Mark],
    is_shown: impl Fn(&RepoPath) -> bool,
) -> Vec<&'a Mark> {
    let mut found = Vec::new();
    let mut before = by_key(base);
    for ((kind, key), after) in by_key(change) {
        let before = before.remove(&(kind, key)).unwrap_or_default();
        found.extend(added(&before, &after, &is_shown));
    }
    found.extend(added_skipped_tests(base, change, &is_shown));
    found.extend(removed_tests(base, change, &is_shown));
    found.sort_by(|a, b| (&a.file, a.line, a.kind, &a.key).cmp(&(&b.file, b.line, b.kind, &b.key)));
    found
}

type ByKey<'a> = BTreeMap<(MarkKind, &'a str), Vec<&'a Mark>>;

fn by_key(marks: &[Mark]) -> ByKey<'_> {
    let mut by_key = ByKey::new();
    let suppressions = marks.iter().filter(|mark| {
        matches!(
            mark.kind,
            MarkKind::SuppressionComment | MarkKind::LintSuppression
        )
    });
    for mark in suppressions {
        by_key.entry((mark.kind, &mark.key)).or_default().push(mark);
    }
    by_key
}

/// Those above the number of the base, in the files where there are more than before; those that the base does not have
/// first.
fn added<'a>(
    before: &[&Mark],
    after: &[&'a Mark],
    is_shown: &impl Fn(&RepoPath) -> bool,
) -> Vec<&'a Mark> {
    let surplus = after.len().saturating_sub(before.len());
    if surplus == 0 {
        return Vec::new();
    }
    let known: HashSet<&str> = before.iter().map(|mark| mark.key.as_str()).collect();
    let (old, new) = (per_file(before), per_file(after));
    let has_more = |file: &RepoPath| new.get(file) > old.get(file).or(Some(&0));
    let mut candidates: Vec<&Mark> = after
        .iter()
        .copied()
        .filter(|mark| has_more(&mark.file))
        .collect();
    candidates.sort_by(|a, b| {
        let rank = |mark: &Mark| (!is_shown(&mark.file), known.contains(mark.key.as_str()));
        let last_first = (&b.file, b.line).cmp(&(&a.file, a.line));
        rank(a).cmp(&rank(b)).then(last_first)
    });
    candidates.into_iter().take(surplus).collect()
}

fn per_file<'a>(marks: &[&'a Mark]) -> HashMap<&'a RepoPath, usize> {
    let mut per_file = HashMap::new();
    for mark in marks {
        *per_file.entry(&mark.file).or_default() += 1;
    }
    per_file
}

/// A skipped test is named by its test, so a renamed one is no more of them: only their number counts.
fn added_skipped_tests<'a>(
    base: &'a [Mark],
    change: &'a [Mark],
    is_shown: &impl Fn(&RepoPath) -> bool,
) -> Vec<&'a Mark> {
    let skipped = |marks: &'a [Mark]| -> Vec<&'a Mark> {
        let marks = marks
            .iter()
            .filter(|mark| mark.kind == MarkKind::SkippedTest);
        marks.collect()
    };
    added(&skipped(base), &skipped(change), is_shown)
}

/// The tests of the base whose name the change has fewer times, when the change has fewer tests.
fn removed_tests<'a>(
    base: &'a [Mark],
    change: &[Mark],
    is_shown: &impl Fn(&RepoPath) -> bool,
) -> Vec<&'a Mark> {
    let tests = |marks: &[Mark]| {
        marks
            .iter()
            .filter(|mark| mark.kind == MarkKind::Test)
            .count()
    };
    let fewer = tests(base).saturating_sub(tests(change));
    if fewer == 0 {
        return Vec::new();
    }
    let mut left: HashMap<&str, usize> = HashMap::new();
    for mark in change.iter().filter(|mark| mark.kind == MarkKind::Test) {
        *left.entry(&mark.key).or_default() += 1;
    }
    let mut gone = Vec::new();
    for mark in base.iter().filter(|mark| mark.kind == MarkKind::Test) {
        match left.get_mut(mark.key.as_str()) {
            Some(count) if *count > 0 => *count -= 1,
            _ => gone.push(mark),
        }
    }
    gone.sort_by_key(|mark| !is_shown(&mark.file));
    gone.truncate(fewer);
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(kind: MarkKind, file: &str, line: usize, key: &str) -> Mark {
        Mark {
            kind,
            file: RepoPath::new(file).unwrap(),
            line,
            key: key.to_owned(),
        }
    }

    fn found(base: &[Mark], change: &[Mark]) -> Vec<String> {
        let found = needs_human(base, change, |_| true).into_iter();
        found
            .map(|mark| {
                format!(
                    "{}:{} {} {}",
                    mark.file,
                    mark.line,
                    mark.kind.name(),
                    mark.key
                )
            })
            .collect()
    }

    const LINT: MarkKind = MarkKind::LintSuppression;

    #[test]
    fn a_mark_more_is_found_where_there_are_more() {
        let base = [mark(LINT, "a.rs", 1, "dead_code")];
        let none: [&str; 0] = [];
        assert_eq!(found(&base, &base), none);
        let moved = [mark(LINT, "b.rs", 9, "dead_code")];
        assert_eq!(found(&base, &moved), none);
        let two = [
            mark(LINT, "a.rs", 1, "dead_code"),
            mark(LINT, "b.rs", 3, "dead_code"),
        ];
        assert_eq!(found(&base, &two), ["b.rs:3 lint_suppression dead_code"]);
        let other = [mark(LINT, "a.rs", 1, "unused")];
        assert_eq!(found(&base, &other), ["a.rs:1 lint_suppression unused"]);
        let three = [
            mark(LINT, "a.rs", 1, "x"),
            mark(LINT, "a.rs", 5, "x"),
            mark(LINT, "a.rs", 7, "x"),
        ];
        let expected = ["a.rs:5 lint_suppression x", "a.rs:7 lint_suppression x"];
        assert_eq!(found(&[mark(LINT, "a.rs", 1, "x")], &three), expected);
    }

    #[test]
    fn only_files_with_more_are_where_it_was_added() {
        let base = [mark(LINT, "b.rs", 1, "x")];
        let change = [mark(LINT, "b.rs", 1, "x"), mark(LINT, "a.rs", 9, "x")];
        assert_eq!(found(&base, &change), ["a.rs:9 lint_suppression x"]);
    }

    #[test]
    fn each_test_that_stays_is_counted_once() {
        let test = |name: &str| mark(MarkKind::Test, "a.rs", 1, name);
        let base = [test("one"), test("one"), test("two")];
        assert_eq!(found(&base, &[test("one")]).len(), 2);
    }

    #[test]
    fn kinds_are_counted_apart() {
        let base = [mark(MarkKind::SkippedTest, "a.rs", 1, "t")];
        let change = [mark(MarkKind::SuppressionComment, "a.rs", 1, "t")];
        assert_eq!(found(&base, &change), ["a.rs:1 pierzu_ignore t"]);
    }

    #[test]
    fn those_that_are_shown_come_first() {
        let base = [mark(LINT, "b/old.rs", 1, "x")];
        let change = [mark(LINT, "z/new.rs", 1, "x"), mark(LINT, "a/x.rs", 1, "x")];
        let in_a = |file: &RepoPath| file.as_str().starts_with("a/");
        let found = needs_human(&base, &change, in_a);
        assert_eq!(found[0].file.as_str(), "a/x.rs");
        let test = |file: &str, name: &str| mark(MarkKind::Test, file, 1, name);
        let base = [test("a/x.rs", "old"), test("b/y.rs", "deleted")];
        let change = [test("a/x.rs", "new")];
        let in_b = |file: &RepoPath| file.as_str().starts_with("b/");
        assert_eq!(needs_human(&base, &change, in_b)[0].key, "deleted");
    }

    #[test]
    fn a_renamed_skipped_test_is_no_more_of_them() {
        let skipped = |name: &str| mark(MarkKind::SkippedTest, "a.rs", 1, name);
        let none: [&str; 0] = [];
        assert_eq!(found(&[skipped("slow")], &[skipped("slow_network")]), none);
        let more = [skipped("slow"), skipped("fast")];
        assert_eq!(
            found(&[skipped("slow")], &more),
            ["a.rs:1 skipped_test fast"]
        );
    }

    #[test]
    fn fewer_tests_name_those_that_are_gone() {
        let test = |file: &str, name: &str| mark(MarkKind::Test, file, 1, name);
        let base = [
            test("a.rs", "one"),
            test("a.rs", "two"),
            test("a.rs", "three"),
        ];
        let none: [&str; 0] = [];
        let moved = [
            test("b.rs", "one"),
            test("a.rs", "two"),
            test("a.rs", "three"),
        ];
        assert_eq!(found(&base, &moved), none);
        let renamed = [
            test("a.rs", "uno"),
            test("a.rs", "two"),
            test("a.rs", "three"),
        ];
        assert_eq!(found(&base, &renamed), none);
        let fewer = [test("a.rs", "two")];
        let expected = ["a.rs:1 removed_test one", "a.rs:1 removed_test three"];
        assert_eq!(found(&base, &fewer), expected);
        let one_renamed = [test("a.rs", "uno"), test("a.rs", "three")];
        assert_eq!(found(&base, &one_renamed).len(), 1);
        assert_eq!(
            found(&base, &[test("a.rs", "one"), test("a.rs", "one")]).len(),
            1
        );
    }
}
