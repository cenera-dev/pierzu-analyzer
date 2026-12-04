//! Production code that the change made test code: most metrics leave test code out, so it would hide its problems.

use super::file_pairs;
use super::unit_text::{self, TextHash};
use crate::{AnalyzedFile, RepoPath, Unit};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// A place in the change.
#[derive(Debug)]
pub struct MadeTestCode {
    pub file: RepoPath,
    /// 1-based.
    pub line: usize,
    pub what: String,
}

/// Files that were production code and are test code as a whole now, and production functions whose code is in test code
/// now: as many as the production code has fewer of that code and the test code more. Only code that `had_findings` in the
/// base: code without problems hides none.
pub fn became_test_code(
    base: &[AnalyzedFile],
    change: &[AnalyzedFile],
    had_findings: impl Fn(&RepoPath, Option<&str>) -> bool,
) -> Vec<MadeTestCode> {
    let whole_files = whole_files(base, change, &had_findings);
    let mut found: Vec<MadeTestCode> = whole_files
        .iter()
        .map(|file| MadeTestCode {
            file: file.path().clone(),
            line: 1,
            what: "the whole file".to_owned(),
        })
        .collect();
    if !has_functions_with_findings(base, &had_findings) {
        return found;
    }
    let (base_hashes, change_hashes) = (function_hashes(base), function_hashes(change));
    let mut moved = moved_functions([base, change], [&base_hashes, &change_hashes], had_findings);
    let whole: HashSet<&RepoPath> = whole_files.iter().map(|file| file.path()).collect();
    let files = change.iter().zip(&change_hashes);
    let (whole_files, others): (Vec<_>, Vec<_>) =
        files.partition(|(file, _)| whole.contains(file.path()));
    for (_, hash) in whole_files.into_iter().flat_map(|(_, hashes)| hashes) {
        if let Some(count) = moved.get_mut(hash) {
            *count = count.saturating_sub(1);
        }
    }
    for (file, unit, hash) in others
        .into_iter()
        .flat_map(|(file, hashes)| functions_of(file, hashes))
    {
        let left = moved.get_mut(hash).filter(|left| **left > 0);
        if let Some(left) = left.filter(|_| unit.is_test) {
            *left -= 1;
            found.push(MadeTestCode {
                file: file.path().clone(),
                line: unit.name_line,
                what: format!("the function `{}`", unit.name),
            });
        }
    }
    found
}

/// The files of the change paired with a production file of the base that had findings, and that are test code as a whole.
fn whole_files<'a>(
    base: &[AnalyzedFile],
    change: &'a [AnalyzedFile],
    had_findings: &impl Fn(&RepoPath, Option<&str>) -> bool,
) -> Vec<&'a AnalyzedFile> {
    if !change.iter().any(is_all_test) {
        return Vec::new();
    }
    let origins = file_pairs::pair(base, change);
    let was_production = |origin: usize| {
        let origin = &base[origin];
        !is_all_test(origin) && had_findings(origin.path(), None)
    };
    let pairs = change.iter().zip(origins);
    let pairs =
        pairs.filter(|(file, origin)| origin.is_some_and(was_production) && is_all_test(file));
    pairs.map(|(file, _)| file).collect()
}

/// For each code of a production function with findings: how many the production code has fewer of, at most as many as the
/// test code has more of.
fn moved_functions(
    [base, change]: [&[AnalyzedFile]; 2],
    [base_hashes, change_hashes]: [&[FunctionHashes<'_>]; 2],
    had_findings: impl Fn(&RepoPath, Option<&str>) -> bool,
) -> HashMap<TextHash, usize> {
    let [base_production, base_tests] = function_counts(base, base_hashes);
    let [change_production, change_tests] = function_counts(change, change_hashes);
    let mut moved = how_many_more(base_production, &change_production);
    let with_findings = functions_with_findings(base, base_hashes, had_findings);
    let more_in_tests = how_many_more(change_tests, &base_tests);
    moved.retain(|hash, count| {
        *count = (*count).min(more_in_tests.get(hash).copied().unwrap_or(0));
        *count > 0 && with_findings.contains(hash)
    });
    moved
}

/// How many more of each code `more` has than `than`.
fn how_many_more(
    mut more: HashMap<TextHash, usize>,
    than: &HashMap<TextHash, usize>,
) -> HashMap<TextHash, usize> {
    for (hash, count) in &mut more {
        *count = count.saturating_sub(than.get(hash).copied().unwrap_or(0));
    }
    more
}

fn is_all_test(file: &AnalyzedFile) -> bool {
    let lines = file.parsed().source().lines().count().max(1);
    file.has_test_code() && (1..=lines).all(|line| file.is_test_line(line))
}

/// The functions of a file with the hash of their code.
type FunctionHashes<'a> = Vec<(&'a Unit, TextHash)>;

fn function_hashes(files: &[AnalyzedFile]) -> Vec<FunctionHashes<'_>> {
    files
        .par_iter()
        .map(unit_text::function_code_hashes)
        .collect()
}

fn has_functions_with_findings(
    base: &[AnalyzedFile],
    had_findings: &impl Fn(&RepoPath, Option<&str>) -> bool,
) -> bool {
    base.iter().any(|file| {
        unit_text::functions(file).any(|unit| had_function_findings(file, unit, had_findings))
    })
}

fn had_function_findings(
    file: &AnalyzedFile,
    function: &Unit,
    had_findings: &impl Fn(&RepoPath, Option<&str>) -> bool,
) -> bool {
    had_findings(file.path(), Some(&function.name))
}

fn functions_of<'a>(
    file: &'a AnalyzedFile,
    hashes: &'a FunctionHashes<'a>,
) -> impl Iterator<Item = (&'a AnalyzedFile, &'a Unit, &'a TextHash)> {
    hashes.iter().map(move |(unit, hash)| (file, *unit, hash))
}

fn functions<'a>(
    files: &'a [AnalyzedFile],
    hashes: &'a [FunctionHashes<'a>],
) -> impl Iterator<Item = (&'a AnalyzedFile, &'a Unit, &'a TextHash)> {
    files
        .iter()
        .zip(hashes)
        .flat_map(|(file, hashes)| functions_of(file, hashes))
}

fn functions_with_findings(
    files: &[AnalyzedFile],
    hashes: &[FunctionHashes<'_>],
    had_findings: impl Fn(&RepoPath, Option<&str>) -> bool,
) -> HashSet<TextHash> {
    let functions = functions(files, hashes);
    let with_findings =
        functions.filter(|(file, unit, _)| had_function_findings(file, unit, &had_findings));
    with_findings.map(|(_, _, hash)| *hash).collect()
}

/// How many functions of production code, then of test code, have each code.
fn function_counts(
    files: &[AnalyzedFile],
    hashes: &[FunctionHashes<'_>],
) -> [HashMap<TextHash, usize>; 2] {
    let mut counts = [HashMap::new(), HashMap::new()];
    for (_, unit, hash) in functions(files, hashes) {
        *counts[usize::from(unit.is_test)].entry(*hash).or_default() += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ParsedFile;
    use std::path::PathBuf;

    /// Every function in the folder `tests/` is test code, as for the languages.
    fn analyzed(path: &str, source: &str) -> AnalyzedFile {
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();
        let parsed = ParsedFile::new(PathBuf::from(path), "rust", source.to_owned(), tree);
        let mut units = vec![Unit::file(path.to_owned(), &parsed)];
        units.extend(functions(&parsed));
        let whole = 0..source.len();
        let tests = if path.starts_with("tests/") {
            vec![whole]
        } else {
            Vec::new()
        };
        AnalyzedFile::new(RepoPath::new(path).unwrap(), parsed, units).with_test_ranges(tests)
    }

    fn functions(parsed: &ParsedFile) -> Vec<Unit> {
        let root = parsed.tree().root_node();
        let mut cursor = root.walk();
        root.children(&mut cursor)
            .filter(|node| node.kind() == "function_item")
            .map(|node| {
                let name = node.child_by_field_name("name").unwrap();
                let text = parsed.source()[name.byte_range()].to_owned();
                Unit::function(text, node, node, name)
            })
            .collect()
    }

    fn found(base: &[(&str, &str)], change: &[(&str, &str)]) -> Vec<String> {
        found_where(base, change, |_, _| true)
    }

    fn found_where(
        base: &[(&str, &str)],
        change: &[(&str, &str)],
        had_findings: impl Fn(&RepoPath, Option<&str>) -> bool,
    ) -> Vec<String> {
        let files = |files: &[(&str, &str)]| -> Vec<AnalyzedFile> {
            files
                .iter()
                .map(|(path, text)| analyzed(path, text))
                .collect()
        };
        let found = became_test_code(&files(base), &files(change), had_findings);
        found
            .iter()
            .map(|place| format!("{}:{} {}", place.file, place.line, place.what))
            .collect()
    }

    const F: &str = "fn f() { a(); b(); c(); }\n";

    #[test]
    fn a_file_moved_into_tests_is_found() {
        let expected = ["tests/a.rs:1 the whole file"];
        assert_eq!(found(&[("src/a.rs", F)], &[("tests/a.rs", F)]), expected);
        let none: [&str; 0] = [];
        assert_eq!(found(&[("tests/a.rs", F)], &[("tests/b.rs", F)]), none);
        assert_eq!(found(&[("src/a.rs", F)], &[("src/b.rs", F)]), none);
    }

    #[test]
    fn a_function_copied_into_tests_is_not_found() {
        let none: [&str; 0] = [];
        let change = [("src/a.rs", F), ("tests/t.rs", F)];
        assert_eq!(found(&[("src/a.rs", F), ("tests/t.rs", "")], &change), none);
        let moved = [("src/a.rs", ""), ("tests/t.rs", F)];
        let expected = ["tests/t.rs:1 the function `f`"];
        assert_eq!(
            found(&[("src/a.rs", F), ("tests/t.rs", "")], &moved),
            expected
        );
    }

    #[test]
    fn only_code_with_findings_in_the_base_is_found() {
        let none: [&str; 0] = [];
        let base = [("src/a.rs", F), ("tests/t.rs", "")];
        let moved = [("src/a.rs", ""), ("tests/t.rs", F)];
        assert_eq!(found_where(&base, &moved, |_, _| false), none);
        let in_the_file_only = |_: &RepoPath, unit: Option<&str>| unit.is_none();
        assert_eq!(found_where(&base, &moved, in_the_file_only), none);
        let whole = ["tests/a.rs:1 the whole file"];
        let file_moved = found_where(&[("src/a.rs", F)], &[("tests/a.rs", F)], in_the_file_only);
        assert_eq!(file_moved, whole);
    }

    #[test]
    fn a_deleted_function_whose_code_a_test_had_already_is_not_found() {
        let none: [&str; 0] = [];
        let base = [("src/a.rs", F), ("tests/t.rs", F)];
        assert_eq!(found(&base, &[("src/a.rs", ""), ("tests/t.rs", F)]), none);
    }
}
