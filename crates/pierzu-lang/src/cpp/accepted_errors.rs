//! Valid code where the grammar imagines a missing word but reads everything else as it is.

use super::names::inner_declarator;
use super::test_code::is_block_test;
use crate::walk::has_parent_of_kind;
use pierzu_core::{ParsedFile, error_nodes};
use tree_sitter::Node;

pub(super) fn accepted_errors(file: &ParsedFile) -> Vec<usize> {
    error_nodes(file.tree().root_node())
        .filter(|&error| is_accepted(error, file.source()))
        .map(|error| error.id())
        .collect()
}

fn is_accepted(error: Node, source: &str) -> bool {
    error.is_missing()
        && error.parent().is_some_and(|around| {
            is_default_argument_in_braces(error, around)
                || is_deleted_function(error, around)
                || is_test_call(around, source)
        })
}

/// `TEST_CASE("name") {..}`: a `;` is missing between the call and the block.
fn is_test_call(statement: Node, source: &str) -> bool {
    statement
        .next_named_sibling()
        .is_some_and(|block| is_block_test(block, source))
}

/// `int f(S s = {..})`: a type is missing before the braces.
fn is_default_argument_in_braces(missing: Node, literal: Node) -> bool {
    missing.kind() == "type_identifier"
        && literal.kind() == "compound_literal_expression"
        && has_parent_of_kind(literal, "optional_parameter_declaration")
}

/// `void f() = delete;`: what to delete is missing.
fn is_deleted_function(missing: Node, value: Node) -> bool {
    missing.kind() == "identifier"
        && value.kind() == "delete_expression"
        && is_bare_word(value)
        && value.parent().is_some_and(|holder| {
            // A conversion has no declarator of its own: `operator T() = delete;`.
            let declaration = if holder.kind() == "init_declarator" {
                holder.parent()
            } else {
                Some(holder)
            };
            declaration.is_some_and(is_lone_declaration) && declares_function(holder)
        })
}

/// `delete` and what is missing after it, not `delete[]`.
fn is_bare_word(value: Node) -> bool {
    let mut cursor = value.walk();
    let code = value
        .children(&mut cursor)
        .filter(|child| child.kind() != "comment");
    code.count() == 2
}

/// Outside functions, where a deleted function can stand, and with one name only.
fn is_lone_declaration(declaration: Node) -> bool {
    let in_function = has_parent_of_kind(declaration, "compound_statement");
    let mut cursor = declaration.walk();
    let names = declaration.children_by_field_name("declarator", &mut cursor);
    let has_one_name = names.take(2).count() == 1;
    declaration.kind() == "declaration" && has_one_name && !in_function
}

fn declares_function(holder: Node) -> bool {
    let mut inner = holder.child_by_field_name("declarator");
    while let Some(node) = inner {
        inner = match node.kind() {
            "function_declarator" | "operator_cast" => return true,
            "pointer_declarator"
            | "array_declarator"
            | "pointer_type_declarator"
            | "reference_declarator"
            | "parenthesized_declarator"
            | "attributed_declarator" => inner_declarator(node),
            "qualified_identifier" => node.child_by_field_name("name"),
            _ => None,
        };
    }
    false
}

#[cfg(test)]
mod tests {
    use crate::{Cpp, parse_source};

    #[track_caller]
    fn assert_errors(sources: &[&str], expected: bool) {
        for source in sources {
            let file = parse_source(&Cpp, "a.cpp".into(), (*source).to_owned()).unwrap();
            assert_eq!(file.has_parse_errors(), expected, "{source}");
        }
    }

    #[test]
    fn the_catch2_test_form_is_not_a_parse_error() {
        assert_errors(
            &[
                "TEST_CASE(\"a\", \"[t]\") { SECTION(\"s\") { REQUIRE(1); } }\n",
                "namespace n { SCENARIO(\"x\") {} }\n",
            ],
            false,
        );
    }

    #[test]
    fn a_default_argument_in_braces_is_not_a_parse_error() {
        assert_errors(
            &[
                "int f(S a, S b = {}) { return 1; }",
                "int f(S b = {});",
                "int f(S b = {1, 2}) { return 1; }",
                "int f(S a = {}, S b = {1}) { return 1; }",
                "int f(S = {}) { return 1; }",
                "int f(const S& b = {}, int c = 1) { return 1; }",
                "int f(std::span<S*> b = {}) { return 1; }",
                "int f(std::span<const S> b = {});",
                "struct X { int f(const S& b = {}) const { return 1; } };",
                "struct X { X(S b = {}) : a(1) {} int a; };",
                "struct X { explicit X(S b = {}); };",
                "auto l = [](S b = {}) { return 1; };",
                "template <class U> int f(U u = {}) { return 1; }",
                "namespace n { int f(S b = { }) { return 1; } }",
                "int f(S b = {{1}, {2}}) { return 1; }",
                "int f(S b = {.a = 1}) { return 1; }",
            ],
            false,
        );
    }

    #[test]
    fn a_deleted_function_is_not_a_parse_error() {
        assert_errors(
            &[
                "void g() = delete;",
                "void operator<<(N, N) = delete;",
                "N& operator<<(N& a, int b) = delete;",
                "N* g(int) = delete;",
                "int* const g(int) = delete;",
                "const int* const g(int) = delete;",
                "int* __restrict g(int) = delete;",
                "int g(int) [[msvc::noinline]] = delete;",
                "void (g(int)) = delete;",
                "int (&g(int))[2] = delete;",
                "int S::*g(int) = delete;",
                "auto g(int) -> int = delete;",
                "void g() = delete /*c*/;",
                "void g() = delete // c\n;",
                "void g() = /*c*/ delete;",
                "S& /*c*/ g(int) = delete;",
                "S&& /*c*/ g(int) = delete;",
                "int (& /*c*/ g(int))[2] = delete;",
                "int (/*c*/ &g(int))[2] = delete;",
                "void (__cdecl g)() = delete;",
                "struct X { template <class Y> operator Y() = delete; };",
                "struct X { template <class Y> operator Y*() const = delete; };",
                "template <class Y> struct W { operator int(); }; template <> W<int>::operator int() = delete;",
                "template <class Y> struct W { void g(); }; template <> void W<int>::g() = delete;",
                "extern \"C++\" { void g() = delete; }",
                "#if 1\nvoid g() = delete;\n#endif\n",
                "template <class X> void g() = delete;",
                "template <class X> void g() {} template <> void g<int>() = delete;",
                "struct X { template <class Y> void g(Y) = delete; };",
                "namespace n { void g() = delete; }",
                "void g() noexcept = delete;",
                "constexpr int g(S b = {}) = delete;",
                "struct X { friend void operator+(X, X) = delete; };",
            ],
            false,
        );
    }

    /// The grammar reads a comparison and loses the function, so accepting the missing word would hide that.
    #[test]
    fn a_function_read_as_a_comparison_is_a_parse_error() {
        assert_errors(&["int f(std::span<S* const> b = {}) { return 1; }"], true);
    }

    #[test]
    fn other_errors_still_count() {
        assert_errors(
            &[
                "void f() { g(1) }\n",
                "not_a_test(\"a\") {}\n",
                "TEST_CASE(\"a\") {}\nint main( {\n",
                "void f() { x = delete; }",
                "int x = delete;",
                "void f() { delete; }",
                "int f(S b = ) { return 1; }",
                "int f(S b = {) { return 1; }",
                "int f(S b = {}, = 2) { return 1; }",
                "int x = 1 + {};",
                "void f() { g(1 + {}); }",
                "int f(S b = 1 + {}) { return 1; }",
                "int f(S b = = {}) { return 1; }",
                "void f() = delete delete;",
                "void g() = delete[];",
                "void g() = ::delete[];",
                "template <class T> void k(T) = delete[];",
                "void h() { void g() = delete; }",
                "void h() { if (a) { void g() = delete; } }",
                "int x = 1, g() = delete;",
                "int g() = delete, x = 1;",
                "void f() { g(1, ); }",
            ],
            true,
        );
    }
}
