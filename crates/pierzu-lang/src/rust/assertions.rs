//! Rust tests that check nothing: no assertion macro, no panicking unwrap, no `?` and no asserting helper of the file
//! in their body, and no `#[should_panic]`.

use super::attributes::{
    attribute_items_above, attribute_of, is_test_attribute, last_path_name, last_segment, path,
};
use super::test_code::test_functions;
use crate::test_assertions::{
    AssertionNames, Helper, TestWithoutAssertion, asserting_helpers, is_empty,
};
use crate::walk::{descendants, descendants_outside};
use crate::{Language, Rust};
use pierzu_core::ParsedFile;
use std::collections::HashSet;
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
    let tests = test_functions(file, is_test_or_case_attribute);
    if tests.is_empty() {
        return Vec::new();
    }
    let checks = Checks::of(file, added_assertions, &tests);
    tests
        .into_iter()
        .filter_map(|function| checks.without_assertion(function))
        .collect()
}

/// `#[test]`, `#[tokio::test]` or rstest's `#[rstest]`.
fn is_test_or_case_attribute(attribute: Node, source: &str) -> bool {
    is_test_attribute(attribute, source) || last_segment(attribute, source) == Some("rstest")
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
        let attributes: Vec<&str> = attribute_items_above(function)
            .filter_map(attribute_of)
            .filter_map(|attribute| path(attribute, source))
            .collect();
        // `skipped_tests` reads `#[ignore]` only next to `#[test]`, not next to `#[rstest]`.
        let skips_or_panics = attributes
            .iter()
            .any(|path| matches!(*path, "should_panic" | "ignore"));
        if unreadable || skips_or_panics || is_empty(body, |node| Rust.is_comment(node)) {
            return None;
        }
        // A test can return only `()` or a type that reports an error, whatever its name.
        let returns_errors = function
            .child_by_field_name("return_type")
            .is_some_and(|returned| returned.kind() != "unit_type");
        let asserts = descendants_outside(body, is_function_item).any(|node| {
            (returns_errors && node.kind() == "?")
                || call_of(node, source).is_some_and(|call| {
                    is_assertion(call, &self.names)
                        || self.asserting_helpers.contains(call.name)
                        || (returns_errors && ERROR_RETURNS.contains(&call.name))
                })
        });
        if asserts {
            return None;
        }
        let name = function.child_by_field_name("name")?;
        let first = attribute_items_above(function).last().unwrap_or(function);
        let text = source[name.byte_range()].to_owned();
        Some(TestWithoutAssertion::at(text, first, function))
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

    #[test]
    fn unreadable_tests_are_not_reported() {
        assert!(reported("#[test]\nfn a() { let = = ; run(); }\n", &[]).is_empty());
    }
}
