//! Reading a file without the text its project ignores, where that does not make the parser read less.

use crate::{Language, ParseError};
use pierzu_core::{ParsedFile, Unit};
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::ops::Range;
use tree_sitter::Node;

/// Of up to four attempts each.
const MOST_REPEATS: usize = 4;

type Bytes = Range<usize>;

/// `source` with spaces for the `ignored` ranges (in source order), except those whose spaces make readable code
/// unreadable.
pub(crate) fn parse_ignoring(
    language: &dyn Language,
    source: &str,
    ignored: Vec<Bytes>,
    mut parse: impl FnMut(String) -> Result<ParsedFile, ParseError>,
) -> Result<ParsedFile, ParseError> {
    let file = parse(blanked(source, &ignored))?;
    if !file.has_parse_errors() {
        return Ok(file);
    }
    let original = Original::new(language, parse(source.to_owned())?);
    let damage = original.damage_in(&file);
    let mut best = Reading {
        ignored,
        file,
        damage,
    };
    'repeats: for _ in 0..MOST_REPEATS {
        if best.damage.is_empty() {
            break;
        }
        let mut attempts = Vec::new();
        for ignored in best.with_less_ignored() {
            let file = match parse(blanked(source, &ignored)) {
                Err(ParseError::OverLimit { .. }) => break 'repeats,
                file => file?,
            };
            let damage = original.damage_in(&file);
            attempts.push(Reading {
                ignored,
                file,
                damage,
            });
        }
        let least = attempts
            .into_iter()
            .min_by_key(|attempt| (attempt.damage.len(), Reverse(attempt.ignored.len())));
        best = least.unwrap_or(best);
    }
    Ok(if best.damage.is_empty() {
        best.file
    } else {
        original.file
    })
}

struct Reading {
    /// In source order, like `damage`.
    ignored: Vec<Bytes>,
    file: ParsedFile,
    damage: Vec<Bytes>,
}

impl Reading {
    /// What to ignore instead: without the texts that may have caused all the damage, or the first of it.
    fn with_less_ignored(&self) -> Vec<Vec<Bytes>> {
        let suspects: BTreeSet<Vec<usize>> = [&self.damage[..], &self.damage[..1]]
            .into_iter()
            .flat_map(|blamed| {
                [
                    texts_before(blamed, &self.ignored),
                    texts_inside(blamed, &self.ignored),
                ]
            })
            .filter(|suspects| !suspects.is_empty())
            .collect();
        suspects
            .iter()
            .map(|suspects| without(&self.ignored, suspects))
            .collect()
    }
}

struct Original {
    file: ParsedFile,
    /// In source order. Bytes are the same in every reading, because spaces take the place of the ignored text.
    readable_functions: Vec<Bytes>,
}

impl Original {
    fn new(language: &dyn Language, file: ParsedFile) -> Self {
        let readable_functions = readable_functions(language, &file)
            .into_iter()
            .map(|unit| unit.node_bytes)
            .collect();
        Self {
            readable_functions,
            file,
        }
    }

    /// The errors in code of `file` that could be read before, in source order.
    fn damage_in(&self, file: &ParsedFile) -> Vec<Bytes> {
        let root = file.tree().root_node();
        let errors = file.unaccepted_errors(root).map(|error| error.byte_range());
        if !self.file.has_parse_errors() {
            return errors.collect();
        }
        let damaged = self.damaged_code(file, root);
        let mut errors: Vec<Bytes> = errors
            .filter(|error| {
                let next = damaged.partition_point(|code| code.end < error.start);
                damaged
                    .get(next)
                    .is_some_and(|code| code.start <= error.end)
            })
            .collect();
        errors.sort_by_key(|error| error.start);
        errors
    }

    /// The code now around the functions that can no longer be read, in source order and without overlaps.
    fn damaged_code(&self, file: &ParsedFile, root: Node) -> Vec<Bytes> {
        let functions: Vec<Bytes> = self
            .readable_functions
            .iter()
            .map(|function| without_leading_space(file.source(), function))
            .collect();
        let mut damaged: Vec<Bytes> = nodes_around(root, &functions)
            .into_iter()
            .filter(|node| file.first_unaccepted_error(*node).is_some())
            .map(|node| node.byte_range())
            .collect();
        damaged.sort_by_key(|code| code.start);
        merge_touching(&mut damaged);
        damaged
    }
}

/// In source order.
pub(crate) fn readable_functions(language: &dyn Language, file: &ParsedFile) -> Vec<Unit> {
    let mut functions = language.function_units(file);
    functions.sort_by_key(|unit| unit.node_bytes.start);
    let bytes: Vec<Bytes> = functions
        .iter()
        .map(|unit| unit.node_bytes.clone())
        .collect();
    let around = nodes_around(file.tree().root_node(), &bytes);
    functions
        .into_iter()
        .zip(around)
        .filter(|(_, node)| file.first_unaccepted_error(*node).is_none())
        .map(|(unit, _)| unit)
        .collect()
}

/// `sorted` by start.
pub(crate) fn merge_touching(sorted: &mut Vec<Bytes>) {
    sorted.dedup_by(|next, code| {
        let touches = next.start <= code.end;
        if touches {
            code.end = code.end.max(next.end);
        }
        touches
    });
}

fn without_leading_space(source: &str, bytes: &Bytes) -> Bytes {
    let text = &source[bytes.clone()];
    bytes.end - text.trim_start().len()..bytes.end
}

/// For each of `ranges` (sorted by start), the smallest node that holds it. Walks the tree once.
fn nodes_around<'tree>(root: Node<'tree>, ranges: &[Bytes]) -> Vec<Node<'tree>> {
    let mut around = vec![root; ranges.len()];
    let mut to_visit: Vec<(Node, Vec<usize>)> = vec![(root, (0..ranges.len()).collect())];
    while let Some((node, held)) = to_visit.pop() {
        for &at in &held {
            around[at] = node;
        }
        to_visit.extend(held_by_children(node, &held, ranges));
    }
    around
}

/// The children of `node` that hold some of the `held` ranges, with those ranges.
fn held_by_children<'tree>(
    node: Node<'tree>,
    held: &[usize],
    ranges: &[Bytes],
) -> Vec<(Node<'tree>, Vec<usize>)> {
    let mut holders: Vec<(Node, Vec<usize>)> = Vec::new();
    let mut next = 0;
    for child in node.children(&mut node.walk()) {
        let bytes = child.byte_range();
        let mut inside = Vec::new();
        while let Some(&at) = held.get(next).filter(|&&at| ranges[at].start < bytes.end) {
            next += 1;
            inside.extend(
                (bytes.start <= ranges[at].start && ranges[at].end <= bytes.end).then_some(at),
            );
        }
        if !inside.is_empty() {
            holders.push((child, inside));
        }
    }
    holders
}

/// For each error, the last ignored text that starts before it. Sorted, without repetitions.
fn texts_before(errors: &[Bytes], ignored: &[Bytes]) -> Vec<usize> {
    suspects(errors, |error| {
        ignored
            .partition_point(|text| text.start < error.start)
            .checked_sub(1)
    })
}

/// For each error, the first ignored text inside or right after it. Sorted, without repetitions.
fn texts_inside(errors: &[Bytes], ignored: &[Bytes]) -> Vec<usize> {
    suspects(errors, |error| {
        let first = ignored.partition_point(|text| text.start < error.start);
        let text = ignored.get(first)?;
        (text.start <= error.end + 1).then_some(first)
    })
}

fn suspects(errors: &[Bytes], suspect: impl Fn(&Bytes) -> Option<usize>) -> Vec<usize> {
    let mut suspects: Vec<usize> = errors.iter().filter_map(suspect).collect();
    suspects.sort_unstable();
    suspects.dedup();
    suspects
}

fn without(ignored: &[Bytes], suspects: &[usize]) -> Vec<Bytes> {
    ignored
        .iter()
        .enumerate()
        .filter(|(at, _)| suspects.binary_search(at).is_err())
        .map(|(_, text)| text.clone())
        .collect()
}

fn blanked(source: &str, ranges: &[Bytes]) -> String {
    let mut text = String::with_capacity(source.len());
    for range in ranges {
        text.push_str(&source[text.len()..range.start]);
        text.extend(std::iter::repeat_n(' ', range.len()));
    }
    text.push_str(&source[text.len()..]);
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, IgnoredMacros, ParseSettings, Rust, parse_source, parse_source_with};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn settings() -> ParseSettings {
        ParseSettings {
            ignored_macros: IgnoredMacros::new(["API".to_owned()]).unwrap(),
            ..ParseSettings::default()
        }
    }

    /// What the parser is given when `API` is listed.
    fn read(source: &str) -> String {
        let path = PathBuf::from("a.cpp");
        let file = parse_source_with(&Cpp, path, source.to_owned(), &settings()).unwrap();
        file.source().to_owned()
    }

    #[test]
    fn ignored_text_becomes_spaces_and_everything_keeps_its_place() {
        assert_eq!(
            read("\u{e9};\r\nAPI int x;\nclass API X {};\n"),
            "\u{e9};\r\n    int x;\nclass     X {};\n"
        );
    }

    #[test]
    fn a_language_without_ignored_text_reads_everything() {
        let file = parse_source_with(&Rust, "a.rs".into(), "fn API() {}".to_owned(), &settings());
        assert_eq!(file.unwrap().source(), "fn API() {}");
    }

    #[test]
    fn text_is_put_back_where_spaces_make_readable_code_unreadable() {
        for source in [
            "API extern template class X<long>;\nvoid zz() { abort(); }\n",
            "extern API template class X<long>;\nvoid zz() { abort(); }\n",
            "struct Q { LOG API void f() { abort(); } };\n",
            "struct Op { [[nodiscard]] API friend int plus(Op, Op) { abort(); return 1; } };\n",
        ] {
            assert_eq!(read(source), source);
        }
    }

    #[test]
    fn a_repeat_over_a_limit_keeps_the_reading_found_so_far() {
        let source = "int API;\nvoid zz() { abort(); }\n";
        let mut parses = 0;
        let parse = |text: String| {
            parses += 1;
            match parses {
                1 => parse_source(
                    &Cpp,
                    "a.cpp".into(),
                    "int    ;\nvoid zz( { abort(); }\n".to_owned(),
                ),
                2 => parse_source(&Cpp, "a.cpp".into(), text),
                _ => Err(ParseError::OverLimit {
                    path: "a.cpp".into(),
                    limit: crate::Limit::ParseTime(Duration::ZERO),
                }),
            }
        };
        let file = parse_ignoring(&Cpp, source, vec![Range { start: 4, end: 7 }], parse).unwrap();
        assert_eq!(file.source(), source);
        assert!(parses > 2, "{parses}");
    }

    #[test]
    fn other_uses_in_the_file_stay_ignored() {
        let good = "class API Y { void f() { abort(); } };\n";
        let bad = "API extern template class X<long>;\nvoid zz() { abort(); }\n";
        for source in [format!("{good}{bad}"), format!("{bad}{good}")] {
            let expected = source.replace("class API Y", "class     Y");
            assert_eq!(read(&source), expected);
        }
    }

    #[test]
    fn an_error_that_was_there_before_puts_nothing_back() {
        let source = "API void f(int a, B b = {}) { = }\nclass API Y { void g() { abort(); } };\n";
        assert_eq!(read(source), source.replace("API", "   "));
    }

    #[test]
    fn an_explicit_instantiation_is_read_without_the_macro() {
        let source = "template class alignas(8) API X<short>;\n";
        assert_eq!(read(source), all_spaces(source));
    }

    #[test]
    fn a_class_that_was_read_as_a_function_stays_a_class() {
        let source = "class API Settings {\n    int a;\n};\nvoid f() { = }\n";
        assert_eq!(read(source), source.replace("API", "   "));
    }

    const CLASSES: usize = 20;

    fn exported_classes() -> String {
        (0..CLASSES)
            .map(|at| {
                format!("class API S{at} : public Base {{ API void close() {{ abort(); }} }};\n")
            })
            .collect()
    }

    fn all_spaces(source: &str) -> String {
        source.replace("API", "   ")
    }

    #[test]
    fn a_constructor_does_not_stop_the_macros_around_it_from_being_ignored() {
        for source in [
            "API Foo::Foo() { g(); }\nclass API Sink : public Base { API void close() { abort(); } };\nclass OTHER Third : public Base { void m() { g(); } };\n",
            "struct Sink { void sh() OTHER { g(); } API void c() { abort(); } API Sink() { g(); } };\n",
            "struct API Sink : public Base { API Sink() { g(); } API static void close() { abort(); } void sh() OTHER { g(); } };\n",
        ] {
            assert_eq!(read(source), all_spaces(source));
        }
    }

    #[test]
    fn an_old_error_next_to_a_readable_function_puts_nothing_back() {
        let split = "#if 1\nvoid q(int a) {\n  if (a) {\n#else\nvoid q(long a) {\n  if (a > 1) {\n#endif\n  g(); } }\n";
        let members = "API void m1() { abort(); } API void m2() { abort(); }\n";
        for source in [
            format!("{split}{}", exported_classes()),
            format!("{split}{members}"),
            format!("class API Y {{ void f() {{ abort(); }} }};\n{split}"),
        ] {
            assert_eq!(read(&source), all_spaces(&source));
        }
    }

    #[test]
    fn one_bad_use_does_not_undo_the_good_ones() {
        let bad = "LOG API template <class T> struct Y { void f() { abort(); } };\n";
        let good = exported_classes();
        for (before, after) in [("", &*good), (&*good, ""), (&*good, &*good)] {
            let expected = format!("{}{bad}{}", all_spaces(before), all_spaces(after));
            assert_eq!(read(&format!("{before}{bad}{after}")), expected);
        }
    }

    #[test]
    fn many_bad_uses_are_put_back_together() {
        let bad =
            "API extern template class X<long>;\nvoid zz() { abort(); }\n".repeat(MOST_REPEATS * 3);
        let good = "class API Y { void f() { abort(); } };\n";
        assert_eq!(
            read(&format!("{good}{bad}")),
            format!("{}{bad}", all_spaces(good))
        );
    }

    #[test]
    fn the_same_text_is_not_parsed_twice() {
        let source = "struct Q { LOG API void f() { abort(); } };\n";
        let mut texts = Vec::new();
        let parsed = parse_ignoring(&Cpp, source, std::iter::once(15..18).collect(), |text| {
            texts.push(text.clone());
            parse_source(&Cpp, "a.cpp".into(), text)
        });
        assert_eq!(parsed.unwrap().source(), source);
        assert_eq!(texts.len(), 3, "{texts:#?}");
    }

    #[test]
    fn functions_without_space_between_them_have_their_own_nodes() {
        let file = parse_source(&Cpp, "a.cpp".into(), "void f(){}void g(){}".to_owned()).unwrap();
        let functions = [0..10, 10..20];
        let around: Vec<Bytes> = nodes_around(file.tree().root_node(), &functions)
            .iter()
            .map(|node| node.byte_range())
            .collect();
        assert_eq!(around, functions);
    }

    #[test]
    fn code_that_touches_is_merged() {
        let mut code = vec![0..5, 1..3, 5..9, 11..12];
        merge_touching(&mut code);
        assert_eq!(code, [0..9, 11..12]);
    }

    #[test]
    fn reading_takes_time_in_proportion_to_the_text() {
        let pieces = [
            ("API F() { }\n", "void z() { a b c = ; }\n"),
            ("API extern template class X<long>;\n", "void zz() { }\n"),
        ];
        for (first, second) in pieces {
            let source = first.repeat(8_000) + &second.repeat(8_000);
            let settings = ParseSettings {
                limits: crate::parse::without_limits(),
                ..settings()
            };
            let start = Instant::now();
            parse_source_with(&Cpp, "a.cpp".into(), source, &settings).unwrap();
            assert!(start.elapsed() < Duration::from_secs(60), "{first:?}");
        }
    }

    #[test]
    fn the_file_is_read_as_it_is_when_the_repeats_are_not_enough() {
        let source = "API int x;".repeat(MOST_REPEATS + 2);
        let uses = (0..MOST_REPEATS + 2)
            .map(|at| at * 10..at * 10 + 3)
            .collect();
        let mut readings = 0;
        let file = parse_ignoring(&Cpp, &source, uses, |text| {
            readings += 1;
            let text = if text == source {
                "int x;".to_owned()
            } else {
                "= ".repeat(50)
            };
            parse_source(&Cpp, "a.cpp".into(), text)
        });
        assert_eq!(file.unwrap().source(), "int x;");
        assert!(readings <= 4 * MOST_REPEATS + 2, "{readings}");
    }
}
