//! C++ tests that check nothing: no assertion macro, no `assert`, `static_assert` or `throw`, and no asserting helper of
//! the file in their body.

use super::names::Names;
use super::test_code::{MacroTest, macro_test_parts};
use crate::test_assertions::{
    AssertionNames, Helper, TestWithoutAssertion, asserting_helpers, is_empty,
};
use crate::walk::{descendants, descendants_outside};
use crate::{Cpp, Language};
use pierzu_core::ParsedFile;
use std::collections::HashSet;
use tree_sitter::Node;

const ASSERTION_PREFIXES: &[&str] = &[
    "EXPECT_",
    "ASSERT_",
    "GTEST_EXPECT_",
    "GTEST_ASSERT_",
    "ADD_FAILURE",
    "CHECK",
    "REQUIRE",
    "STATIC_CHECK",
    "STATIC_REQUIRE",
    "BOOST_CHECK",
    "BOOST_REQUIRE",
    "BOOST_TEST",
    "SUEVE_EXPECT_",
    "SUEVE_ASSERT_",
];
const ASSERTION_NAMES: &[&str] = &[
    "FAIL",
    "FAIL_CHECK",
    "GTEST_FAIL",
    "BOOST_FAIL",
    "BOOST_ERROR",
    "SUEVE_FAIL",
    "SUEVE_ADD_FAILURE",
    "assert",
];
/// They end the program, so the test fails, as with Rust's `panic!`. Only free functions: `scope.exit()` is another
/// function.
const PROGRAM_ENDS: &[&str] = &["abort", "terminate", "exit", "quick_exit", "_Exit"];
const ASSERTION_KEYWORDS: &[&str] = &["static_assert", "throw"];
/// The test macros of sueve, a Google Test look-alike.
const SUEVE_TEST_MACROS: &[&str] = &["SUEVE_TEST", "SUEVE_TEST_F"];
/// sueve and Catch2 skip a test with them when it runs; `skipped_tests` does not know them.
const SKIPPING_MACROS: &[&str] = &["SKIP", "SUEVE_SKIP"];

pub(super) fn tests_without_assertions(
    file: &ParsedFile,
    added_assertions: &[String],
) -> Vec<TestWithoutAssertion> {
    let tests = macro_test_parts(file, SUEVE_TEST_MACROS);
    if tests.is_empty() {
        return Vec::new();
    }
    let checks = Checks::of(file, added_assertions, &tests);
    let source = file.source();
    tests
        .into_iter()
        .filter(|test| !checks.is_not_reported(test.body))
        .map(|test| TestWithoutAssertion::at(test.name(source), test.call, test.body))
        .collect()
}

struct Checks<'a> {
    file: &'a ParsedFile,
    names: AssertionNames<'a>,
    asserting_helpers: HashSet<&'a str>,
}

impl<'a> Checks<'a> {
    /// A test body is no helper.
    fn of(file: &'a ParsedFile, added_assertions: &'a [String], tests: &[MacroTest]) -> Self {
        let names = AssertionNames {
            prefixes: ASSERTION_PREFIXES,
            names: ASSERTION_NAMES,
            added: added_assertions,
        };
        let test_bodies: HashSet<usize> = tests.iter().map(|test| test.body.id()).collect();
        let declarators = Names::new(file.source());
        let helpers: Vec<Helper> = descendants(file.tree().root_node())
            .filter(|node| {
                let body = || node.child_by_field_name("body");
                !(is_function(*node) && body().is_some_and(|body| test_bodies.contains(&body.id())))
            })
            .filter_map(|node| helper(node, file.source(), &names, &declarators))
            .collect();
        Self {
            file,
            names,
            asserting_helpers: asserting_helpers(&helpers),
        }
    }

    /// A body with an assertion or a skip, an empty one, or one the parser could not read.
    fn is_not_reported(&self, body: Node) -> bool {
        let source = self.file.source();
        is_empty(body, |node| Cpp.is_comment(node))
            || self.file.first_unaccepted_error(body).is_some()
            || descendants_outside(body, is_function).any(|node| {
                let name = called_name(node, source);
                asserts(node, name, &self.names)
                    || name.is_some_and(|name| {
                        self.asserting_helpers.contains(name) || SKIPPING_MACROS.contains(&name)
                    })
            })
    }
}

/// A function, or a macro whose text is read as words.
fn helper<'source>(
    node: Node,
    source: &'source str,
    names: &AssertionNames,
    declarators: &Names,
) -> Option<Helper<'source>> {
    match node.kind() {
        "function_definition" => {
            let body = node.child_by_field_name("body")?;
            let (_, name) = declarators.declarator_name(node.child_by_field_name("declarator")?)?;
            let mut asserting = false;
            let mut calls = Vec::new();
            for node in descendants_outside(body, is_function) {
                let called = called_name(node, source);
                asserting |= asserts(node, called, names);
                calls.extend(called);
            }
            Some(Helper {
                name: &source[name.byte_range()],
                asserts: asserting,
                calls,
            })
        }
        "preproc_def" | "preproc_function_def" => {
            let name = node.child_by_field_name("name")?;
            let text = &source[node.child_by_field_name("value")?.byte_range()];
            let words: Vec<&str> = text
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .filter(|word| !word.is_empty())
                .collect();
            Some(Helper {
                name: &source[name.byte_range()],
                asserts: words.iter().any(|word| {
                    names.asserts(word)
                        || ASSERTION_KEYWORDS.contains(word)
                        || PROGRAM_ENDS.contains(word)
                }),
                calls: words,
            })
        }
        _ => None,
    }
}

/// `called` is what `node` calls, if anything.
fn asserts(node: Node, called: Option<&str>, names: &AssertionNames) -> bool {
    ASSERTION_KEYWORDS.contains(&node.kind())
        || called.is_some_and(|name| {
            names.asserts(name) || (PROGRAM_ENDS.contains(&name) && calls_a_free_function(node))
        })
}

fn is_function(node: Node) -> bool {
    node.kind() == "function_definition"
}

/// A macro without arguments used as a statement: `CHECK_ALL_GOOD;`.
fn is_macro_statement(node: Node) -> bool {
    node.kind() == "identifier"
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == "expression_statement")
}

/// `abort()`, `std::exit(1)`; not a method (`scope.exit()`).
fn calls_a_free_function(node: Node) -> bool {
    node.child_by_field_name("function")
        .is_some_and(|callee| matches!(callee.kind(), "identifier" | "qualified_identifier"))
}

/// The name a call calls: `f` in `f(..)`, `ns::f(..)`, `object.f(..)` and `f<T>(..)`, and a macro used as a statement.
fn called_name<'source>(node: Node, source: &'source str) -> Option<&'source str> {
    if is_macro_statement(node) {
        return Some(&source[node.byte_range()]);
    }
    if node.kind() != "call_expression" {
        return None;
    }
    let mut callee = node.child_by_field_name("function")?;
    loop {
        callee = match callee.kind() {
            "qualified_identifier" | "template_function" => callee.child_by_field_name("name")?,
            "field_expression" => callee.child_by_field_name("field")?,
            "identifier" | "field_identifier" => return Some(&source[callee.byte_range()]),
            _ => return None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;

    fn reported(source: &str, added: &[&str]) -> Vec<(usize, String)> {
        let file = parse_source(&Cpp, "tests/a.cpp".into(), source.to_owned()).unwrap();
        let added: Vec<String> = added.iter().map(|name| (*name).to_owned()).collect();
        tests_without_assertions(&file, &added)
            .into_iter()
            .map(|test| (*test.lines.start(), test.name))
            .collect()
    }

    #[test]
    fn a_test_is_named_by_its_call_and_spans_its_body() {
        let source = "TEST(Math,\n     Adds) {\n    add(1, 2);\n}\n";
        let file = parse_source(&Cpp, "tests/a.cpp".into(), source.to_owned()).unwrap();
        assert_eq!(
            tests_without_assertions(&file, &[]),
            [TestWithoutAssertion {
                name: "TEST(Math, Adds)".to_owned(),
                lines: 1..=4,
            }]
        );
    }

    #[test]
    fn added_names_assert_as_prefixes() {
        let source = "TEST(A, B) { MY_CHECK_EQ(1, 1); }\nTEST(A, C) { add(1); }\n";
        assert_eq!(
            reported(source, &[]),
            [(1, "TEST(A, B)".to_owned()), (2, "TEST(A, C)".to_owned())]
        );
        assert_eq!(reported(source, &["MY_"]), [(2, "TEST(A, C)".to_owned())]);
    }

    #[test]
    fn helpers_are_called_by_any_path() {
        let source = "namespace h { void same(int a) { EXPECT_EQ(a, 1); } }\nstruct F { void near(int a) { assert(a); } };\n\
                      TEST(A, B) { h::same(1); }\nTEST(A, C) { F f; f.near(1); }\nTEST(A, D) { other(1); }\n";
        assert_eq!(reported(source, &[]), [(5, "TEST(A, D)".to_owned())]);
    }

    #[test]
    fn a_section_is_part_of_its_test() {
        let source = "TEST_CASE(\"a\") {\n    SECTION(\"b\") { add(1); }\n}\nTEST_CASE(\"c\") {\n    SECTION(\"d\") { REQUIRE(1); }\n}\n";
        assert_eq!(reported(source, &[]), [(1, "TEST_CASE(\"a\")".to_owned())]);
    }
}
