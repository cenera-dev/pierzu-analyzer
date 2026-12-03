//! C++ tests that check nothing: no assertion macro, no `assert`, `static_assert` or `throw`, and no asserting helper of
//! the file in their body.

use super::names::Names;
use super::test_code::{MacroTest, macro_test_parts};
use crate::test_assertions::{
    AssertionNames, Helper, LiteralKinds, TestWithoutAssertion, asserting_helpers, assertion,
    is_empty, outermost,
};
use crate::walk::{descendants, descendants_outside};
use crate::{Cpp, Language};
use pierzu_core::{CodeWords, ParsedFile, TestAssertions};
use std::collections::HashSet;
use std::ops::Range;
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
    // The test says on purpose that it passes when it runs to its end.
    "SUCCEED",
    "GTEST_SUCCEED",
    "SUEVE_SUCCEED",
    // sueve's own tests fail through the functions that its macros call.
    "report_failure",
    "FailureBuilder",
];
/// They end the program, so the test fails, as with Rust's `panic!`. Only free functions: `scope.exit()` is another
/// function.
const PROGRAM_ENDS: &[&str] = &["abort", "terminate", "exit", "quick_exit", "_Exit"];
const ASSERTION_KEYWORDS: &[&str] = &["static_assert", "throw"];
/// sueve and Catch2 skip a test with them when it runs (sueve's own tests with the functions its macro calls);
/// `skipped_tests` does not know them.
const SKIPPING_CALLS: &[&str] = &["SKIP", "SUEVE_SKIP", "report_skip", "SkipBuilder"];

pub(super) fn tests_without_assertions(
    file: &ParsedFile,
    added_assertions: &[String],
) -> Vec<TestWithoutAssertion> {
    let tests = macro_test_parts(file);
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

pub(super) fn test_assertions(
    file: &ParsedFile,
    added_assertions: &[String],
) -> Vec<TestAssertions> {
    let tests = macro_test_parts(file);
    if tests.is_empty() {
        return Vec::new();
    }
    let checks = Checks::of(file, added_assertions, &tests);
    let code = CodeWords::new(file, |node| Cpp.is_comment(node));
    let source = file.source();
    tests
        .into_iter()
        .filter(|test| file.first_unaccepted_error(test.body).is_none())
        .map(|test| TestAssertions {
            name: test.name(source),
            line: test.call.start_position().row + 1,
            code: code.of(test.bytes.clone()),
            assertions: outermost(
                checks
                    .assertions(test.body)
                    .map(|node| (node, node.byte_range())),
            )
            .map(|place| assertion(&place, &checked_literals(place.0, source), source))
            .collect(),
        })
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
        let skips = |node: Node| {
            called_name(node, source).is_some_and(|name| SKIPPING_CALLS.contains(&name))
        };
        is_empty(body, |node| Cpp.is_comment(node))
            || self.file.first_unaccepted_error(body).is_some()
            || descendants_outside(body, is_function).any(|node| self.asserts(node) || skips(node))
    }

    fn assertions<'tree>(&self, body: Node<'tree>) -> impl Iterator<Item = Node<'tree>> {
        descendants_outside(body, is_function).filter(move |node| self.asserts(*node))
    }

    fn asserts(&self, node: Node) -> bool {
        let name = called_name(node, self.file.source());
        asserts(node, name, &self.names)
            || name.is_some_and(|name| self.asserting_helpers.contains(name))
    }
}

const LITERALS: LiteralKinds = LiteralKinds {
    is_literal: |node| {
        matches!(
            node.kind(),
            "number_literal"
                | "string_literal"
                | "raw_string_literal"
                | "concatenated_string"
                | "char_literal"
                | "user_defined_literal"
                | "true"
                | "false"
                | "null"
        )
    },
    is_message,
};

/// `assert(ok && "why")`: the text only names the check.
fn is_message(literal: Node) -> bool {
    let parent = literal.parent();
    let operator = parent.and_then(|parent| parent.child_by_field_name("operator"));
    literal.kind() != "number_literal" && operator.is_some_and(|operator| operator.kind() == "&&")
}

/// The literals of the arguments of an assertion call; without the message, the last argument, of a `..._MESSAGE`
/// macro; none of a call that ends the program or of a failure, whose argument is its message (`FAIL("why")`).
fn checked_literals(node: Node, source: &str) -> Vec<Range<usize>> {
    let Some(name) = called_name(node, source) else {
        return Vec::new();
    };
    let Some(arguments) = node.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let fails = name != "assert" && ASSERTION_NAMES.contains(&name);
    let checked = if fails || PROGRAM_ENDS.contains(&name) {
        0
    } else if name.ends_with("_MESSAGE") {
        let mut cursor = arguments.walk();
        let commas = arguments
            .children(&mut cursor)
            .filter(|child| child.kind() == ",");
        commas.count()
    } else {
        usize::MAX
    };
    LITERALS.in_arguments(arguments, checked)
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

    fn assertions(source: &str) -> Vec<TestAssertions> {
        let file = parse_source(&Cpp, "tests/a.cpp".into(), source.to_owned()).unwrap();
        test_assertions(&file, &[])
    }

    fn literals(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn assertions_are_counted_with_the_literals_they_check() {
        let source = "bool check(int a, int b) { EXPECT_EQ(a, b); return true; }\n\
                      TEST(A, B) {\n  EXPECT_EQ(name(), \"a\") << \"why\";\n  EXPECT_NEAR(ratio(), -1.5, 0.1);\n  \
                      assert(ok() && \"named\");\n  check(count(), 7);\n  BOOST_CHECK_MESSAGE(count() == 2, \"w\");\n  \
                      run();\n  std::exit(3);\n  EXPECT_EQ(name(), \"a\" \"b\");\n  EXPECT_TRUE(check(count(), 8));\n}\n\
                      TEST(A, Empty) {}\n";
        let [checked, empty] = &assertions(source)[..] else {
            panic!("{:?}", assertions(source));
        };
        let found = checked.assertions.iter();
        let found: Vec<(usize, Vec<String>)> =
            found.map(|one| (one.line, one.literals.clone())).collect();
        let expected = [
            (3, literals(&["\"a\""])),
            (4, literals(&["-1.5", "0.1"])),
            (5, literals(&[])),
            (6, literals(&["7"])),
            (7, literals(&["2"])),
            (9, literals(&[])),
            (10, literals(&["\"a\" \"b\""])),
            (11, literals(&["8"])),
        ];
        assert_eq!(found, expected);
        assert_eq!((checked.name.as_str(), checked.line), ("TEST(A, B)", 2));
        assert_eq!(
            checked.assertions[1].without_literals,
            "EXPECT_NEAR(ratio(), _ , _ )"
        );
        assert_eq!((empty.name.as_str(), empty.line), ("TEST(A, Empty)", 13));
        assert!(empty.assertions.is_empty());
    }

    #[test]
    fn a_failure_checks_no_value() {
        let source = "TEST(A, B) { FAIL(\"why\"); }\n";
        let [test] = &assertions(source)[..] else {
            panic!();
        };
        let literals: Vec<&Vec<String>> = test.assertions.iter().map(|one| &one.literals).collect();
        assert_eq!(literals, [&Vec::<String>::new()]);
    }

    #[test]
    fn an_unreadable_test_has_no_count() {
        let source = "TEST(A, B) { int = ; EXPECT_EQ(1, 1); }\nTEST(A, C) { EXPECT_EQ(1, 1); }\n";
        let names: Vec<String> = assertions(source)
            .into_iter()
            .map(|test| test.name)
            .collect();
        assert_eq!(names, ["TEST(A, C)"]);
    }

    #[test]
    fn a_section_is_part_of_its_test() {
        let source = "TEST_CASE(\"a\") {\n    SECTION(\"b\") { add(1); }\n}\nTEST_CASE(\"c\") {\n    SECTION(\"d\") { REQUIRE(1); }\n}\n";
        assert_eq!(reported(source, &[]), [(1, "TEST_CASE(\"a\")".to_owned())]);
    }
}
