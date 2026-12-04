//! Rust tests that check nothing: no assertion macro, no panicking unwrap, no `?` and no asserting helper of the file
//! in their body, and no `#[should_panic]`.

use super::attributes::{
    attribute_items_above, attribute_of, first_attribute_or_itself, last_path_name, path,
};
use super::constant_result::is_literal;
use super::test_code::test_functions;
use crate::test_assertions::{
    AssertionNames, Helper, LiteralKinds, Place, TestWithoutAssertion, asserting_helpers,
    assertion, is_empty, outermost,
};
use crate::walk::{descendants, descendants_outside};
use crate::{Language, Rust};
use pierzu_core::{CodeWords, ParsedFile, TestAssertions};
use std::collections::HashSet;
use std::ops::Range;
use tree_sitter::Node;

const ASSERTION_PREFIXES: &[&str] = &["assert", "debug_assert", "prop_assert"];
/// The test fails when they run; `todo!` and `unimplemented!` too, so the test does not pass whatever the code does.
const ASSERTION_NAMES: &[&str] = &["panic", "unreachable", "todo", "unimplemented"];
/// In a test that returns a `Result`, they return an error, so the test fails: `anyhow::ensure!`, `bail!`, `Err(..)`.
const ERROR_RETURNS: &[&str] = &["ensure", "bail", "Err"];
/// They panic on the value they do not expect.
const PANICKING_METHODS: &[&str] = &["unwrap", "expect", "unwrap_err", "expect_err"];

/// What a node calls, by name.
#[derive(Clone, Copy)]
struct Call<'source> {
    name: &'source str,
    is_method: bool,
}

pub(super) fn tests_without_assertions(
    file: &ParsedFile,
    added_assertions: &[String],
) -> Vec<TestWithoutAssertion> {
    for_each_test(file, added_assertions, |checks, test| {
        checks.without_assertion(test)
    })
}

/// `#[should_panic]` is the first assertion, at its line.
pub(super) fn test_assertions(
    file: &ParsedFile,
    added_assertions: &[String],
) -> Vec<TestAssertions> {
    let code = CodeWords::new(file, |node| Rust.is_comment(node));
    for_each_test(file, added_assertions, |checks, test| {
        checks.assertions_of(test, &code)
    })
}

fn for_each_test<T>(
    file: &ParsedFile,
    added_assertions: &[String],
    read: impl for<'a> Fn(&Checks<'a>, Node) -> Option<T>,
) -> Vec<T> {
    let tests = test_functions(file);
    if tests.is_empty() {
        return Vec::new();
    }
    let checks = Checks::of(file, added_assertions, &tests);
    tests
        .into_iter()
        .filter_map(|function| read(&checks, function))
        .collect()
}

struct Checks<'a> {
    file: &'a ParsedFile,
    names: AssertionNames<'a>,
    asserting_helpers: HashSet<&'a str>,
}

impl<'a> Checks<'a> {
    /// A test is no helper: a test named after the function it tests would hide the tests that call that function.
    fn of(file: &'a ParsedFile, added_assertions: &'a [String], tests: &[Node]) -> Self {
        let names = AssertionNames {
            prefixes: ASSERTION_PREFIXES,
            names: ASSERTION_NAMES,
            added: added_assertions,
        };
        let test_ids: HashSet<usize> = tests.iter().map(Node::id).collect();
        let helpers: Vec<Helper> = descendants(file.tree().root_node())
            .filter(|node| !test_ids.contains(&node.id()))
            .filter_map(|node| helper(node, file.source(), &names))
            .collect();
        Self {
            file,
            names,
            asserting_helpers: asserting_helpers(&helpers),
        }
    }

    fn without_assertion(&self, function: Node) -> Option<TestWithoutAssertion> {
        let source = self.file.source();
        let body = function.child_by_field_name("body")?;
        let unreadable = self.file.first_unaccepted_error(function).is_some();
        let should_panic = should_panic(function, source).is_some();
        if unreadable || should_panic || is_empty(body, |node| Rust.is_comment(node)) {
            return None;
        }
        if self.assertions(function, body).next().is_some() {
            return None;
        }
        let name = function.child_by_field_name("name")?;
        let text = source[name.byte_range()].to_owned();
        Some(TestWithoutAssertion::at(
            text,
            first_attribute_or_itself(function),
            function,
        ))
    }

    /// Of a test that the parser reads.
    fn assertions_of(&self, function: Node, code: &CodeWords) -> Option<TestAssertions> {
        let source = self.file.source();
        let body = function.child_by_field_name("body")?;
        let name = function.child_by_field_name("name")?;
        if self.file.first_unaccepted_error(function).is_some() {
            return None;
        }
        let should_panic = should_panic(function, source).map(|attribute| {
            let literals = LITERALS.in_arguments(attribute, usize::MAX);
            assertion(&(attribute, attribute.byte_range()), &literals, source)
        });
        let places = self.assertions(function, body).map(place);
        let in_body = outermost(places)
            .map(|place| assertion(&place, &checked_literals(place.0, source), source));
        let bytes = first_attribute_or_itself(function).start_byte()..function.end_byte();
        Some(TestAssertions {
            name: source[name.byte_range()].to_owned(),
            line: name.start_position().row + 1,
            code: code.of(bytes),
            assertions: should_panic.into_iter().chain(in_body).collect(),
        })
    }

    fn assertions<'tree>(
        &self,
        function: Node<'tree>,
        body: Node<'tree>,
    ) -> impl Iterator<Item = Node<'tree>> {
        let source = self.file.source();
        // A test can return only `()` or a type that reports an error, whatever its name.
        let returns_errors = function
            .child_by_field_name("return_type")
            .is_some_and(|returned| returned.kind() != "unit_type");
        descendants_outside(body, is_function_item).filter(move |node| {
            (returns_errors && node.kind() == "?")
                || call_of(*node, source).is_some_and(|call| {
                    is_assertion(call, &self.names)
                        || self.asserting_helpers.contains(call.name)
                        || (returns_errors && ERROR_RETURNS.contains(&call.name))
                })
        })
    }
}

fn should_panic<'tree>(function: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    attribute_items_above(function)
        .filter_map(attribute_of)
        .find(|attribute| path(*attribute, source) == Some("should_panic"))
}

const LITERALS: LiteralKinds = LiteralKinds {
    is_literal,
    is_message: |_| false,
};

/// Of a macro whose message Pierzu cannot tell apart, which is a text.
const LITERALS_BUT_TEXTS: LiteralKinds = LiteralKinds {
    is_literal,
    is_message: |node| matches!(node.kind(), "string_literal" | "raw_string_literal"),
};

/// The standard assertion macros that check their first argument, then take a message.
const CHECKING_ONE: &[&str] = &["assert", "debug_assert", "prop_assert"];
/// The standard assertion macros that check their first two arguments, then take a message.
const CHECKING_TWO: &[&str] = &[
    "assert_eq",
    "assert_ne",
    "assert_matches",
    "debug_assert_eq",
    "debug_assert_ne",
    "debug_assert_matches",
    "prop_assert_eq",
    "prop_assert_ne",
];

/// The bytes of the literals of what an assertion checks.
fn checked_literals(node: Node, source: &str) -> Vec<Range<usize>> {
    let Some(call) = call_of(node, source) else {
        return Vec::new();
    };
    let Some((arguments, is_macro)) = arguments_of(node) else {
        return Vec::new();
    };
    let (checked, kinds) = checked_arguments(call, is_macro);
    kinds.in_arguments(arguments, checked)
}

/// The leading arguments of a standard assertion macro (its message follows them); all of a function, and all but texts
/// of another macro; none of a panic, an error or a method that unwraps.
fn checked_arguments(call: Call, is_macro: bool) -> (usize, &'static LiteralKinds) {
    let name = call.name;
    if call.is_method || ASSERTION_NAMES.contains(&name) || ERROR_RETURNS.contains(&name) {
        (usize::from(!call.is_method && name == "ensure"), &LITERALS)
    } else if is_macro {
        macro_arguments(name)
    } else {
        (usize::MAX, &LITERALS)
    }
}

fn macro_arguments(name: &str) -> (usize, &'static LiteralKinds) {
    if CHECKING_ONE.contains(&name) {
        (1, &LITERALS)
    } else if CHECKING_TWO.contains(&name) {
        (2, &LITERALS)
    } else {
        (usize::MAX, &LITERALS_BUT_TEXTS)
    }
}

/// A call that a macro's tokens hold is its name, then its arguments.
fn place(node: Node) -> Place {
    let arguments = arguments_of(node).filter(|_| node.kind() == "identifier");
    let end = arguments.map_or(node.end_byte(), |(arguments, _)| arguments.end_byte());
    (node, node.start_byte()..end)
}

/// The arguments of a call that [`call_of`] reads, and whether it is a macro.
fn arguments_of(node: Node) -> Option<(Node, bool)> {
    match node.kind() {
        "macro_invocation" => {
            let mut cursor = node.walk();
            let arguments = node
                .named_children(&mut cursor)
                .find(|child| child.kind() == "token_tree");
            arguments.map(|arguments| (arguments, true))
        }
        "call_expression" => node
            .child_by_field_name("arguments")
            .map(|arguments| (arguments, false)),
        _ => {
            let next = node.next_sibling()?;
            let is_macro = next.kind() == "!";
            let arguments = if is_macro { next.next_sibling()? } else { next };
            (arguments.kind() == "token_tree").then_some((arguments, is_macro))
        }
    }
}

/// A function, or a `macro_rules!` macro whose rules are read as tokens.
fn helper<'source>(
    node: Node,
    source: &'source str,
    names: &AssertionNames,
) -> Option<Helper<'source>> {
    let code = match node.kind() {
        "function_item" => node.child_by_field_name("body")?,
        "macro_definition" => node,
        _ => return None,
    };
    let name = node.child_by_field_name("name")?;
    let mut asserts = false;
    let mut calls = Vec::new();
    for call in descendants_outside(code, is_function_item).filter_map(|node| call_of(node, source))
    {
        asserts |= is_assertion(call, names);
        calls.push(call.name);
    }
    Some(Helper {
        name: &source[name.byte_range()],
        asserts,
        calls,
    })
}

fn is_assertion(call: Call, names: &AssertionNames) -> bool {
    (call.is_method && PANICKING_METHODS.contains(&call.name)) || names.asserts(call.name)
}

fn is_function_item(node: Node) -> bool {
    node.kind() == "function_item"
}

/// What `node` calls: a macro, a function or a method, also as tokens inside a macro call
/// (`println!("{}", x.unwrap())`).
fn call_of<'source>(node: Node, source: &'source str) -> Option<Call<'source>> {
    let text = |node: Node| &source[node.byte_range()];
    let call = |name: Node, is_method| Call {
        name: &source[name.byte_range()],
        is_method,
    };
    match node.kind() {
        "macro_invocation" => Some(call(
            last_path_name(node.child_by_field_name("macro")?)?,
            false,
        )),
        "call_expression" => {
            let mut function = node.child_by_field_name("function")?;
            if function.kind() == "generic_function" {
                function = function.child_by_field_name("function")?;
            }
            match function.kind() {
                "field_expression" => Some(call(function.child_by_field_name("field")?, true)),
                _ => Some(call(last_path_name(function)?, false)),
            }
        }
        "identifier"
            if node
                .parent()
                .is_some_and(|parent| parent.kind() == "token_tree") =>
        {
            let next = node.next_sibling()?;
            let calls =
                next.kind() == "!" || (next.kind() == "token_tree" && text(next).starts_with('('));
            let after_dot = node
                .prev_sibling()
                .is_some_and(|previous| previous.kind() == ".");
            calls.then(|| call(node, after_dot && next.kind() != "!"))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;

    fn reported(source: &str, added: &[&str]) -> Vec<(usize, String)> {
        let file = parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
        let added: Vec<String> = added.iter().map(|name| (*name).to_owned()).collect();
        tests_without_assertions(&file, &added)
            .into_iter()
            .map(|test| (*test.lines.start(), test.name))
            .collect()
    }

    #[test]
    fn a_test_is_named_at_its_name_and_spans_its_attributes() {
        let source = "#[cfg(test)]\nmod tests {\n    #[test]\n    #[serial]\n    fn one() {\n        run();\n    }\n}\n";
        let file = parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
        let found = tests_without_assertions(&file, &[]);
        assert_eq!(
            found,
            [TestWithoutAssertion {
                name: "one".to_owned(),
                lines: 3..=7,
            }]
        );
    }

    #[test]
    fn added_names_assert_as_prefixes_of_macros_and_calls() {
        let source = "#[test]\nfn a() { ensure_eq!(1, 1); }\n#[test]\nfn b() { ensure(1); }\n#[test]\nfn c() { run(1); }\n";
        assert_eq!(
            reported(source, &[]),
            [
                (1, "a".to_owned()),
                (3, "b".to_owned()),
                (5, "c".to_owned())
            ]
        );
        assert_eq!(reported(source, &["ensure"]), [(5, "c".to_owned())]);
    }

    #[test]
    fn a_question_mark_asserts_only_in_a_test_that_returns_an_error() {
        let source = "#[test]\nfn a() -> Result<(), E> { f()?; Ok(()) }\n#[test]\nfn b() -> () { let g = || -> Option<u8> { f()? }; g(); }\n";
        assert_eq!(reported(source, &[]), [(3, "b".to_owned())]);
    }

    fn assertions(source: &str) -> Vec<TestAssertions> {
        let file = parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
        test_assertions(&file, &["ensure_total".to_owned()])
    }

    /// The line and the literals of each assertion of the only test.
    fn checked(source: &str) -> Vec<(usize, Vec<String>)> {
        let [test] = &assertions(source)[..] else {
            panic!("{:?}", assertions(source));
        };
        let found = test.assertions.iter();
        found.map(|one| (one.line, one.literals.clone())).collect()
    }

    fn literals(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn assertions_are_counted_with_the_literals_they_check() {
        let source = "#[test]\n#[should_panic(expected = \"full\")]\nfn one() -> Result<(), E> {\n    \
                      assert_eq!(total(1), -42, \"at {}\", 3);\n    assert!(x == 1.5, \"x\");\n    \
                      let y = f().expect(\"m\");\n    check(&y, 'c');\n    g()?;\n    \
                      ensure_total!(y, vec![1, 2]);\n    assert_matches!(y, Some(4));\n    run(5);\n    \
                      assert_gt!(y, 7, \"y\");\n    Ok(())\n}\n\
                      fn check(a: &u8, b: char) { assert!(a == b, \"no\"); }\n";
        let expected = [
            (2, literals(&["\"full\""])),
            (4, literals(&["1", "-42"])),
            (5, literals(&["1.5"])),
            (6, literals(&[])),
            (7, literals(&["'c'"])),
            (8, literals(&[])),
            (9, literals(&["1", "2"])),
            (10, literals(&["4"])),
            (12, literals(&["7"])),
        ];
        assert_eq!(checked(source), expected);
        assert_eq!(assertions(source)[0].line, 3);
    }

    #[test]
    fn an_assertion_inside_another_is_a_part_of_it() {
        let source =
            "#[test]\nfn one() {\n    assert_eq!(parse(\"a\").unwrap(), -3, \"why\");\n}\n";
        let [test] = &assertions(source)[..] else {
            panic!();
        };
        let [assertion] = &test.assertions[..] else {
            panic!("{:?}", test.assertions);
        };
        assert_eq!(assertion.literals, ["\"a\"", "-3"]);
        assert_eq!(
            assertion.without_literals,
            "assert_eq!(parse( _ ).unwrap(), _ , \"why\")"
        );
    }

    #[test]
    fn an_assertion_in_the_tokens_of_a_macro_spans_its_arguments() {
        let source = "#[test]\nfn one() {\n    settings! { assert_eq!(total(1), 42); }\n    \
                      println!(\"{}\", check(3).unwrap());\n}\nfn check(a: u8) { assert!(a > 0); }\n";
        assert_eq!(
            checked(source),
            [
                (3, literals(&["1", "42"])),
                (4, literals(&["3"])),
                (4, literals(&[]))
            ]
        );
        let [test] = &assertions(source)[..] else {
            panic!();
        };
        assert_eq!(
            test.assertions[0].without_literals,
            "assert_eq!(total( _ ), _ )"
        );
    }

    #[test]
    fn a_test_is_counted_even_without_assertions_but_not_when_unreadable() {
        let source = "#[test]\nfn empty() {}\n#[test]\nfn broken() { let = = ; assert!(true); }\n";
        let empty = TestAssertions {
            name: "empty".to_owned(),
            line: 2,
            code: "# [ test ] fn empty ( ) { }".to_owned(),
            assertions: vec![],
        };
        assert_eq!(assertions(source), [empty]);
    }

    #[test]
    fn unreadable_tests_are_not_reported() {
        assert!(reported("#[test]\nfn a() { let = = ; run(); }\n", &[]).is_empty());
    }
}
