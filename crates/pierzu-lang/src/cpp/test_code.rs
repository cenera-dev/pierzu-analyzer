//! Which parts of a C++ file are test code.

use crate::paths::normal_parts;
use crate::walk::collapsed_text;
use crate::walk::next_outside_subtree;
use pierzu_core::ParsedFile;
use std::ops::Range;
use std::path::Path;
use tree_sitter::Node;

const TEST_DIRECTORIES: &[&str] = &["tests", "test", "benches", "examples"];

/// Bodies of these macros and of [`GOOGLE_TEST_MACROS`] parse as functions named after the macro; they are test code,
/// not units.
const OTHER_TEST_MACROS: &[&str] = &[
    "TEST_CASE",
    "TEST_CASE_METHOD",
    "SCENARIO",
    "TEMPLATE_TEST_CASE",
    "TEST_CASE_FIXTURE",
    "BOOST_AUTO_TEST_CASE",
    "BOOST_FIXTURE_TEST_CASE",
    "BOOST_DATA_TEST_CASE",
];

/// Google Test and sueve (a look-alike) macros: the second argument is the test's name.
const GOOGLE_TEST_MACROS: &[&str] = &[
    "TEST",
    "TEST_F",
    "TEST_P",
    "TYPED_TEST",
    "TYPED_TEST_P",
    "SUEVE_TEST",
    "SUEVE_TEST_F",
];

/// The test macros a commented-out test is recognised by.
pub(super) const COMMENTED_OUT_MACROS: &[&str] = &[
    "TEST",
    "TEST_F",
    "TEST_P",
    "TEST_CASE",
    "BOOST_AUTO_TEST_CASE",
];

/// The block test macros that open a section of a test, not a test (they take no tags).
pub(super) const SECTION_MACROS: &[&str] = &["SECTION", "SUBCASE"];

/// Catch2 / doctest macros written without a return type: `TEST_CASE("name") { ... }` parses as a call with a
/// MISSING `;` followed by a separate block.
const BLOCK_TEST_MACROS: &[&str] = &[
    "TEST_CASE",
    "TEST_CASE_METHOD",
    "SCENARIO",
    "TEMPLATE_TEST_CASE",
    "TEST_CASE_FIXTURE",
    "SECTION",
    "SUBCASE",
];

/// The whole file when it is a test file (see [`is_test_file`]); otherwise every test-macro function and every
/// Catch2 / doctest call with its block, in source order.
pub(super) fn test_ranges(file: &ParsedFile) -> Vec<Range<usize>> {
    let source = file.source();
    if is_test_file(file.name_path()) {
        let whole_file = 0..source.len();
        return vec![whole_file];
    }
    let root = file.tree().root_node();
    let mut ranges = Vec::new();
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        let test = test_range(node, source);
        // Tests are never written inside a function, so function bodies are not walked.
        let walk_inside = test.is_none() && node.kind() != "function_definition";
        ranges.extend(test);
        let more =
            (walk_inside && cursor.goto_first_child()) || next_outside_subtree(&mut cursor, root);
        if !more {
            return ranges;
        }
    }
}

/// Looks only where declarations stand.
pub(super) fn statements_without_function(file: &ParsedFile) -> Vec<Range<usize>> {
    let root = file.tree().root_node();
    let mut statements = Vec::new();
    let mut cursor = root.walk();
    loop {
        let node = cursor.node();
        let is_statement = node.kind().ends_with("_statement") && !is_function_pointer(node);
        statements.extend(is_statement.then(|| node.byte_range()));
        let holds_declarations = matches!(
            node.kind(),
            "translation_unit"
                | "namespace_definition"
                | "linkage_specification"
                | "declaration_list"
        ) || node.kind().starts_with("preproc_");
        let more = (holds_declarations && cursor.goto_first_child())
            || next_outside_subtree(&mut cursor, root);
        if !more {
            return statements;
        }
    }
}

/// `void (*name)() = [] {..};`, which the grammar reads as an assignment to the call of `void(*name)`.
fn is_function_pointer(node: Node) -> bool {
    let lambda_target = || {
        let assignment = node.named_child(0)?;
        let lambda = assignment.child_by_field_name("right")?;
        let target = assignment.child_by_field_name("left")?;
        (lambda.kind() == "lambda_expression").then_some(target)
    };
    let declared_name = |target: Node<'_>| {
        let arguments = target
            .child_by_field_name("function")?
            .child_by_field_name("arguments")?;
        let only = arguments.named_child_count() == 1;
        let name = arguments.named_child(0)?;
        (only && name.kind() == "pointer_expression").then_some(())
    };
    lambda_target().and_then(declared_name).is_some()
}

fn test_range(node: Node, source: &str) -> Option<Range<usize>> {
    if is_test_macro_function(node, source) {
        return Some(node.byte_range());
    }
    let call = block_test_call(node, source)?;
    Some(call.start_byte()..node.end_byte())
}

/// Under a `tests/`, `test/`, `benches/` or `examples/` folder at any depth, or named `*_test.*`, `*_tests.*`
/// or `test_*.*`. Matched ignoring ASCII case (`Tests/FooTest_test.CPP`), which marks more code as test code:
/// the conservative side.
pub(super) fn is_test_file(path: &Path) -> bool {
    let parts = normal_parts(path);
    let Some((name, directories)) = parts.split_last() else {
        return false;
    };
    let in_test_directory = directories.iter().any(|directory| {
        TEST_DIRECTORIES
            .iter()
            .any(|test| directory.eq_ignore_ascii_case(test))
    });
    let name = name.to_ascii_lowercase();
    let test_name = name.contains("_test.")
        || name.contains("_tests.")
        || name
            .strip_prefix("test_")
            .is_some_and(|rest| rest.contains('.'));
    in_test_directory || test_name
}

/// Each test that a macro writes, by the call that names it: `TEST(Math, Adds)`, `TEST_CASE("adds")`.
pub(super) fn macro_tests(file: &ParsedFile) -> Vec<(usize, String)> {
    let source = file.source();
    let mut tests: Vec<(usize, String)> = macro_test_parts(file)
        .into_iter()
        .map(|test| (test.call.start_position().row + 1, test.name(source)))
        .collect();
    tests.sort();
    tests
}

/// A test that a macro writes: the call that names it and its body.
pub(super) struct MacroTest<'tree> {
    pub call: Node<'tree>,
    pub body: Node<'tree>,
    /// As test code: for a test written as a function, the whole function.
    pub bytes: Range<usize>,
}

impl MacroTest<'_> {
    pub(super) fn name(&self, source: &str) -> String {
        collapsed_text(source, self.call)
            .trim_end_matches(';')
            .to_owned()
    }
}

/// Each test that a macro writes, in source order.
pub(super) fn macro_test_parts(file: &ParsedFile) -> Vec<MacroTest<'_>> {
    let source = file.source();
    let mut tests = Vec::new();
    let mut stack = vec![file.tree().root_node()];
    while let Some(node) = stack.pop() {
        let test = if is_test_macro_function(node, source) {
            let parts = node.child_by_field_name("declarator");
            let parts = parts.zip(node.child_by_field_name("body"));
            parts.map(|(call, body)| (call, body, node.byte_range()))
        } else {
            block_test_call(node, source)
                .filter(|call| !is_section(*call, source))
                .map(|call| (call, node, call.start_byte()..node.end_byte()))
        };
        if let Some((call, body, bytes)) = test {
            tests.push(MacroTest { call, body, bytes });
            continue;
        }
        if is_compiled_out(node, source) {
            stack.extend(node.child_by_field_name("alternative"));
            continue;
        }
        // Tests are never written inside a function, as `test_ranges` reads them.
        if node.kind() != "function_definition" {
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
    }
    tests.sort_by_key(|test| test.call.start_byte());
    tests
}

/// `#if 0`: what it holds is not compiled.
fn is_compiled_out(node: Node, source: &str) -> bool {
    let condition = node
        .child_by_field_name("condition")
        .filter(|_| node.kind() == "preproc_if");
    condition.is_some_and(|condition| source[condition.byte_range()].trim() == "0")
}

/// `SECTION("a") { ... }` in a test is a part of it, not a test.
fn is_section(call: Node, source: &str) -> bool {
    let function = call
        .named_child(0)
        .and_then(|call| call.child_by_field_name("function"));
    function.is_some_and(|name| SECTION_MACROS.contains(&&source[name.byte_range()]))
}

/// `TEST(Suite, Name) { ... }`: a function definition whose declarator is a call-like use of a test macro.
pub(super) fn is_test_macro_function(node: Node, source: &str) -> bool {
    called_macro(node).is_some_and(|(name, _)| {
        let name = &source[name.byte_range()];
        GOOGLE_TEST_MACROS.contains(&name) || OTHER_TEST_MACROS.contains(&name)
    })
}

/// The suite and the test name of a Google Test macro function (`TEST(Suite, Name) { ... }`): its first two arguments.
pub(super) fn google_test_names<'tree>(
    node: Node<'tree>,
    source: &str,
) -> Option<[Node<'tree>; 2]> {
    let (name, declarator) = called_macro(node)?;
    if !GOOGLE_TEST_MACROS.contains(&&source[name.byte_range()]) {
        return None;
    }
    let parameters = declarator.child_by_field_name("parameters")?;
    let mut cursor = parameters.walk();
    let mut arguments = parameters
        .named_children(&mut cursor)
        .filter(|argument| argument.kind() != "comment");
    Some([arguments.next()?, arguments.next()?])
}

/// The name and declarator of a function definition that reads as a macro call: `NAME(...) { ... }`.
fn called_macro(node: Node) -> Option<(Node, Node)> {
    if node.kind() != "function_definition" {
        return None;
    }
    let declarator = node
        .child_by_field_name("declarator")
        .filter(|declarator| declarator.kind() == "function_declarator")?;
    let name = declarator
        .child_by_field_name("declarator")
        .filter(|name| name.kind() == "identifier")?;
    Some((name, declarator))
}

/// The block of a Catch2 / doctest test: right after a statement that calls a block test macro and is missing
/// its `;`.
pub(super) fn is_block_test(block: Node, source: &str) -> bool {
    block_test_call(block, source).is_some()
}

/// The statement calling the test macro whose block `block` is.
pub(super) fn block_test_call<'tree>(block: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    // The form always leaves a MISSING `;`, so blocks in error-free code are never tests and skip the sibling scan.
    if block.kind() != "compound_statement"
        || !block.parent().is_some_and(|parent| parent.has_error())
    {
        return None;
    }
    let statement = block
        .prev_named_sibling()
        .filter(|statement| statement.kind() == "expression_statement")?;
    let missing_semicolon = statement
        .child(statement.child_count().saturating_sub(1))
        .is_some_and(|last| last.is_missing());
    let macro_name =
        call_by_plain_name(statement).and_then(|call| call.child_by_field_name("function"));
    let is_test = missing_semicolon
        && macro_name.is_some_and(|name| BLOCK_TEST_MACROS.contains(&&source[name.byte_range()]));
    is_test.then_some(statement)
}

/// The call that the statement is, when it calls a plain name, as a macro is called.
pub(super) fn call_by_plain_name(statement: Node) -> Option<Node> {
    statement
        .named_child(0)
        .filter(|call| call.kind() == "call_expression")
        .filter(|call| {
            call.child_by_field_name("function")
                .is_some_and(|name| name.kind() == "identifier")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, parse_source};

    fn test_code(source: &str) -> Vec<String> {
        let file = parse_source(&Cpp, "src/a.cpp".into(), source.to_string()).unwrap();
        test_ranges(&file)
            .into_iter()
            .map(|range| source[range].to_string())
            .collect()
    }

    #[test]
    fn tests_of_macros_are_named_by_their_call() {
        let source = "TEST(Math, Adds) { f(); }\nTEST_F(Fix,\n  Two) {}\nTEST_CASE(\"adds\") { SECTION(\"a\") { f(); } }\nvoid helper() {}\n\
                      #if 0\nTEST(Math, Off) {}\n#else\nTEST(Math, On) {}\n#endif\n";
        let file = parse_source(&Cpp, "tests/a.cpp".into(), source.to_string()).unwrap();
        let expected = [
            (1, "TEST(Math, Adds)"),
            (2, "TEST_F(Fix, Two)"),
            (4, "TEST_CASE(\"adds\")"),
            (9, "TEST(Math, On)"),
        ];
        assert_eq!(
            macro_tests(&file),
            expected.map(|(line, name)| (line, name.to_owned()))
        );
    }

    #[test]
    fn test_files_are_found_by_folder_or_name() {
        for path in [
            "tests/a.cpp",
            "libs/geo/test/a.cpp",
            "benches/speed.cc",
            "examples/demo.cpp",
            "src/shape_test.cpp",
            "src/shape_tests.hpp",
            "src/test_shape.cpp",
            "src/shape_test.inl.h",
            "Tests/Shape.CPP",
            "src/Shape_Test.cpp",
        ] {
            assert!(is_test_file(Path::new(path)), "{path}");
        }
        for path in [
            "src/shape.cpp",
            "src/latest.cpp",
            "src/contest_x.cpp",
            "src/testing/a.cpp",
            "src/test_",
            "test.cpp",
            "src/shapetest.cpp",
        ] {
            assert!(!is_test_file(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn a_test_file_is_test_code_as_a_whole() {
        let source = "int f() { return 1; }\n";
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_string())
            .unwrap()
            .with_name_path("tests/a.cpp".into());
        let whole_file = 0..source.len();
        assert_eq!(test_ranges(&file), [whole_file]);
    }

    #[test]
    fn test_macro_bodies_are_test_code() {
        let source = "\
int add(int a, int b) { return a + b; }
TEST(Math, Adds) { EXPECT_EQ(add(1, 2), 3); }
namespace n {
TEST_F(Fixture, Works) {}
}
#ifdef BOOST
BOOST_AUTO_TEST_CASE(boost_case) {}
#endif
int TESTING(int x) { return x; }
SUEVE_TEST(Math, Doubles) {}
SUEVE_TEST_F(Fixture, Halves) {}
";
        assert_eq!(
            test_code(source),
            [
                "TEST(Math, Adds) { EXPECT_EQ(add(1, 2), 3); }",
                "TEST_F(Fixture, Works) {}",
                "BOOST_AUTO_TEST_CASE(boost_case) {}",
                "SUEVE_TEST(Math, Doubles) {}",
                "SUEVE_TEST_F(Fixture, Halves) {}",
            ]
        );
    }

    #[test]
    fn catch2_and_doctest_blocks_are_test_code_with_their_call() {
        let source = "\
TEST_CASE(\"a\", \"[t]\") {
    SECTION(\"s\") { REQUIRE(1); }
}
void helper() {}
namespace n { SCENARIO(\"x\") {} }
extern \"C\" { TEST_CASE_FIXTURE(F, \"y\") {} }
";
        assert_eq!(
            test_code(source),
            [
                "TEST_CASE(\"a\", \"[t]\") {\n    SECTION(\"s\") { REQUIRE(1); }\n}",
                "SCENARIO(\"x\") {}",
                "TEST_CASE_FIXTURE(F, \"y\") {}",
            ]
        );
    }

    #[test]
    fn other_blocks_and_calls_are_not_test_code() {
        assert!(
            test_code("void f() { g(); { int x; } }\nint main() { TEST_CASE(\"a\"); }\n")
                .is_empty()
        );
        assert!(test_code("not_a_test(\"a\") {}\n").is_empty());
    }
}
