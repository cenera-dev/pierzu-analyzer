//! C++ tests that don't run: disabled Google Tests, `GTEST_SKIP()`, hidden Catch2 tests, `doctest::skip()` and
//! commented-out test macros.

use super::accepted_forms::has_unread_callee;
use super::test_code::{COMMENTED_OUT_MACROS, SECTION_MACROS, block_test_call, google_test_names};
use crate::walk::{descendants, eq_ignoring_whitespace, starts_its_line};
use crate::{Cpp, Language};
use pierzu_core::{ParsedFile, Skip, SkippedTest};
use tree_sitter::Node;

pub(super) fn skipped_tests(file: &ParsedFile) -> Vec<SkippedTest> {
    let source = file.source();
    let text = |node: Node| &source[node.byte_range()];
    let mut found = Vec::new();
    for node in descendants(file.tree().root_node()) {
        let skip = match node.kind() {
            "function_definition" => google_test_names(node, source)
                .and_then(|[suite, name]| disabled_google_test(node, text(suite), text(name))),
            "compound_statement" => block_test_call(node, source).and_then(|statement| {
                let name = hidden_test_name(statement, source)?;
                Some(SkippedTest::at(statement, &name, Skip::Ignored))
            }),
            "call_expression" if !has_unread_callee(node) => skipping_call(node, source),
            _ => commented_out_macro(node, source),
        };
        found.extend(skip);
    }
    found
}

/// Google Test runs no test whose name or suite name starts with `DISABLED_`. A test of a disabled suite is named in
/// full, so that enabling only its name keeps its name.
fn disabled_google_test(node: Node, suite: &str, name: &str) -> Option<SkippedTest> {
    if suite.starts_with("DISABLED_") {
        Some(SkippedTest::at(
            node,
            &format!("{suite}.{name}"),
            Skip::Ignored,
        ))
    } else if name.starts_with("DISABLED_") {
        Some(SkippedTest::at(node, name, Skip::Ignored))
    } else {
        None
    }
}

/// `GTEST_SKIP()`, or `doctest::skip()` that does skip.
fn skipping_call(call: Node, source: &str) -> Option<SkippedTest> {
    let text = |node: Node| &source[node.byte_range()];
    let callee = call.child_by_field_name("function").map_or("", text);
    let is = |name| eq_ignoring_whitespace(callee, name);
    if is("GTEST_SKIP") {
        Some(SkippedTest::at(call, text(call), Skip::SkippedWhenRun))
    } else if is("doctest::skip") && !skips_nothing(call, source) {
        Some(SkippedTest::at(call, text(call), Skip::Ignored))
    } else {
        None
    }
}

/// A comment that holds a test macro, on a line of its own.
fn commented_out_macro(node: Node, source: &str) -> Option<SkippedTest> {
    let text = &source[node.byte_range()];
    (Cpp.is_comment(node) && is_commented_out_test(text) && starts_its_line(node, source))
        .then(|| SkippedTest::at(node, text.trim_end(), Skip::CommentedOut))
}

/// The name of a Catch2 test hidden from a default run: one of its tags is `[!hide]` or starts with a dot
/// (`[.]`, `[.slow]`). `statement` calls the test macro; the name is its first string argument.
fn hidden_test_name(statement: Node, source: &str) -> Option<String> {
    let call = statement.named_child(0)?;
    let callee = &source[call.child_by_field_name("function")?.byte_range()];
    if SECTION_MACROS.contains(&callee) {
        return None;
    }
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let strings: Vec<&str> = arguments
        .named_children(&mut cursor)
        .filter(|argument| argument.kind() == "string_literal")
        .map(|literal| source[literal.byte_range()].trim_matches('"'))
        .collect();
    let hidden = strings
        .iter()
        .filter(|text| text.starts_with('['))
        .flat_map(|tags| tags.split(']'))
        .filter_map(|tag| tag.strip_prefix('['))
        .any(|tag| tag.starts_with('.') || tag.eq_ignore_ascii_case("!hide"));
    if !hidden {
        return None;
    }
    strings.first().map(|name| (*name).to_owned())
}

/// `doctest::skip(false)`, which leaves the test on.
fn skips_nothing(call: Node, source: &str) -> bool {
    call.child_by_field_name("arguments")
        .is_some_and(|arguments| eq_ignoring_whitespace(&source[arguments.byte_range()], "(false)"))
}

/// `^\s*//\s*(TEST|TEST_F|TEST_P|TEST_CASE|BOOST_AUTO_TEST_CASE)\s*\(`.
fn is_commented_out_test(comment: &str) -> bool {
    let Some(rest) = comment.strip_prefix("//").map(str::trim_start) else {
        return false;
    };
    let name_end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    COMMENTED_OUT_MACROS.contains(&&rest[..name_end])
        && rest[name_end..].trim_start().starts_with('(')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_source;

    /// `line key how` per skipped test.
    fn skipped(source: &str) -> Vec<String> {
        let file = parse_source(&Cpp, "a_test.cpp".into(), source.to_owned()).unwrap();
        skipped_tests(&file)
            .into_iter()
            .map(|found| format!("{} {} {:?}", found.line, found.key, found.how))
            .collect()
    }

    #[test]
    fn disabled_and_skipping_google_tests_are_found() {
        let source = "TEST(S, /* flaky */ DISABLED_a) {}\nTEST_F(DISABLED_S, b) { GTEST_SKIP() << \"x\"; }\nvoid DISABLED_c() {}\n";
        assert_eq!(
            skipped(source),
            [
                "1 DISABLED_a Ignored",
                "2 DISABLED_S.b Ignored",
                "2 GTEST_SKIP() SkippedWhenRun"
            ]
        );
    }

    #[test]
    fn hidden_catch2_tests_and_doctest_skips_are_found() {
        let source = r#"TEST_CASE("a", "[.][slow]") {}
TEST_CASE("b", "[!HIDE]") {}
TEST_CASE("c [.] syntax", "[fast]") { SECTION("[.]") {} }
SCENARIO("d", "[.integration]") {}
TEST_CASE("e" * doctest::skip()) {}
TEST_CASE("f" * doctest::skip( false )) {}
"#;
        assert_eq!(
            skipped(source),
            [
                "1 a Ignored",
                "2 b Ignored",
                "4 d Ignored",
                "5 doctest::skip() Ignored",
            ]
        );
    }

    #[test]
    fn a_comment_after_code_is_not_a_commented_out_test() {
        assert_eq!(
            skipped("// TEST(a, b) {\nint x; // TEST(c, d)\n"),
            ["1 // TEST(a, b) { CommentedOut"]
        );
    }

    #[test]
    fn commented_out_test_macros_match_the_pattern() {
        for comment in [
            "// TEST(a, b) {",
            "//TEST_F (a, b)",
            "  // BOOST_AUTO_TEST_CASE(x)",
        ] {
            assert!(is_commented_out_test(comment.trim_start()), "{comment}");
        }
        for comment in [
            "// TYPED_TEST(a, b)",
            "// TESTING(x)",
            "// see TEST(a, b)",
            "/* TEST(a, b) */",
            "// TEST_SUITE(a)",
        ] {
            assert!(!is_commented_out_test(comment), "{comment}");
        }
    }
}
