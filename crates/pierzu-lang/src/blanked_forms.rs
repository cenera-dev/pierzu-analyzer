//! Reading a file around the valid code that its grammar cannot read.

use crate::ignored_text::{merge_touching, parse_ignoring, readable_functions};
use crate::{Language, ParseError};
use pierzu_core::{BlankedCode, ParsedFile, Unit};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// `file` without the forms its language calls unreadable, each whole or not at all, unless that loses a function that
/// can be read.
pub(crate) fn parse_around_unreadable_forms(
    language: &dyn Language,
    file: ParsedFile,
    parse: impl FnMut(String) -> Result<ParsedFile, ParseError>,
) -> Result<ParsedFile, ParseError> {
    if !file.has_parse_errors() {
        return Ok(file);
    }
    let forms = language.unreadable_forms(&file);
    if forms.is_empty() {
        return Ok(file);
    }
    let mut readable = readable_functions(language, &file);
    readable.retain(|unit| !language.is_misread_function(unit));
    let forms = without_overlaps(outside_functions(forms, &readable));
    if forms.is_empty() {
        return Ok(file);
    }
    let mut parts = forms.concat();
    parts.sort_by_key(|part| part.start);
    let source = file.source();
    let other = match parse_ignoring(language, source, parts.clone(), parse) {
        Err(ParseError::OverLimit { .. }) => return Ok(file),
        other => other?,
    };
    let is_blank = |part: &Range<usize>| other.source()[part.clone()] != source[part.clone()];
    if !has_whole_forms(&forms, is_blank)
        || loses_function(&readable, &language.function_units(&other))
    {
        return Ok(file);
    }
    let blanked = parts
        .iter()
        .filter(|part| is_blank(part))
        .map(|part| BlankedCode {
            start: part.start,
            text: source[part.clone()].to_owned(),
        })
        .collect();
    Ok(other.with_blanked_code(blanked))
}

/// The forms whose parts overlap no part of a form kept before them (by start, the longest first). Parts, not spans: a form
/// of two distant lines leaves the forms between them.
fn without_overlaps(mut forms: Vec<Vec<Range<usize>>>) -> Vec<Vec<Range<usize>>> {
    let start = |form: &[Range<usize>]| form.iter().map(|part| part.start).min();
    let end = |form: &[Range<usize>]| form.iter().map(|part| part.end).max();
    forms.sort_by_key(|form| (start(form), Reverse(end(form))));
    let mut kept: BTreeMap<usize, usize> = BTreeMap::new();
    forms.retain(|form| {
        let overlaps = |part: &Range<usize>| {
            let before = kept.range(..part.end).next_back();
            before.is_some_and(|(_, &end)| end > part.start)
        };
        if form.iter().any(overlaps) {
            return false;
        }
        kept.extend(form.iter().map(|part| (part.start, part.end)));
        true
    });
    forms
}

/// The forms that are in none of the `readable` functions (sorted by start).
fn outside_functions(
    mut forms: Vec<Vec<Range<usize>>>,
    readable: &[Unit],
) -> Vec<Vec<Range<usize>>> {
    let mut functions: Vec<Range<usize>> = readable
        .iter()
        .map(|unit| unit.node_bytes.clone())
        .collect();
    merge_touching(&mut functions);
    let is_inside = |part: &Range<usize>| {
        let next = functions.partition_point(|function| function.end <= part.start);
        functions
            .get(next)
            .is_some_and(|function| function.start <= part.start)
    };
    forms.retain(|form| !form.iter().any(is_inside));
    forms
}

fn has_whole_forms(forms: &[Vec<Range<usize>>], is_blank: impl Fn(&Range<usize>) -> bool) -> bool {
    forms
        .iter()
        .all(|form| form.iter().all(&is_blank) || !form.iter().any(&is_blank))
}

fn loses_function(before: &[Unit], after: &[Unit]) -> bool {
    let starts: BTreeSet<usize> = after.iter().map(|unit| unit.node_bytes.start).collect();
    before
        .iter()
        .any(|unit| !starts.contains(&unit.node_bytes.start))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, parse_source};
    use std::path::PathBuf;

    #[test]
    fn a_form_is_blank_whole_or_not_at_all() {
        let forms = [vec![0..1, 2..3], vec![5..6, 7..8]];
        assert!(has_whole_forms(&forms, |_| true));
        assert!(has_whole_forms(&forms, |part| part.start < 5));
        assert!(has_whole_forms(&forms, |_| false));
        assert!(!has_whole_forms(&forms, |part| part.start != 2));
    }

    #[test]
    fn a_function_that_starts_nowhere_else_is_lost() {
        let units = |source: &str| {
            let file = parse_source(&Cpp, PathBuf::from("a.cpp"), source.to_owned()).unwrap();
            Cpp.function_units(&file)
        };
        let before = units("int f() {} int g() {}");
        assert!(!loses_function(&before, &before));
        assert!(!loses_function(
            &before,
            &units("int f() {} int g() {} int h() {}")
        ));
        assert!(loses_function(&before, &units("int f() {}")));
        assert!(loses_function(&before, &units("int f() {}  int g() {}")));
    }

    #[test]
    fn a_new_reading_over_a_limit_keeps_the_first_one() {
        let source = "struct T { int f(long) { return 1; } };\n\
                      static_assert(std::is_same_v<decltype(&T::f), int (T::*)(long)>);";
        let blanked = parse_source(&Cpp, PathBuf::from("a.cpp"), source.to_owned()).unwrap();
        assert_ne!(
            blanked.source(),
            source,
            "without a limit, the form is blank"
        );
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&Cpp.grammar()).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let as_written = ParsedFile::new("a.cpp".into(), "cpp", source.to_owned(), tree);
        let over_limit = |_| {
            Err(ParseError::OverLimit {
                path: PathBuf::from("a.cpp"),
                limit: crate::Limit::Nesting(1),
            })
        };
        let kept = parse_around_unreadable_forms(&Cpp, as_written, over_limit).unwrap();
        assert_eq!(kept.source(), source);
    }

    #[test]
    fn forms_inside_another_form_are_left_out() {
        let outer = vec![4..6, 6..10, 12..14];
        let inner = vec![7..8, 8..9];
        let next = vec![14..15, 15..16];
        assert_eq!(
            without_overlaps(vec![inner, next.clone(), outer.clone()]),
            [outer, next]
        );
        assert!(without_overlaps(Vec::new()).is_empty());
    }

    #[test]
    fn forms_that_hold_others_are_read() {
        for code in [
            "using P = int V<int S::*>::*;",
            "using P = int V<int V<int S::*>::*>::*;",
            "using P = int W<sizeof(int S::*)>::*;",
            "using P = int W<sizeof(r->*q)>::*;",
            "void g(int V<int S::*>::* p = {}, V<int S::*> q = {});",
        ] {
            let source = format!("void f() {{ }}\n{code}\nvoid h() {{ }}\n");
            let file = parse_source(&Cpp, PathBuf::from("a.cpp"), source).unwrap();
            let names: Vec<String> = Cpp
                .function_units(&file)
                .into_iter()
                .map(|unit| unit.name)
                .collect();
            assert_eq!(names, ["f", "h"], "{code}");
            assert!(!file.has_parse_errors(), "{code}");
        }
    }

    #[test]
    fn forms_inside_readable_functions_are_left_out() {
        let source = "int f() { int S::*p; } int S::*q; int g() { }";
        let file = parse_source(&Cpp, PathBuf::from("a.cpp"), source.to_owned()).unwrap();
        let readable = readable_functions(&Cpp, &file);
        let forms = vec![vec![14..15, 15..17], vec![27..28, 28..30]];
        let kept = outside_functions(forms.clone(), &readable);
        assert_eq!(kept, forms[1..]);
        assert_eq!(outside_functions(forms.clone(), &[]), forms);
    }
}
