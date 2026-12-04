//! Small valid forms that confuse the grammar, which reads everything around them as it is.

use super::test_code::call_by_plain_name;
use crate::walk::{descendants, has_parent_of_kind};
use tree_sitter::Node;

const CALLABLE_OPERATORS: &[&str] = &[
    "+", "-", "*", "/", "%", "^", "&", "|", "~", "!", "=", "<", ">", "+=", "-=", "*=", "/=", "%=",
    "^=", "&=", "|=", "<<", ">>", "<<=", ">>=", "==", "!=", "<=", ">=", "<=>", "&&", "||", "++",
    "--", ",", "->*", "->", "()", "[]",
];

/// `(S**)`: in the pointer expression on the right of a binary expression.
const DEEPEST_ERROR_IN_TYPEID: usize = 3;

const BUILTIN_TYPE_WORDS: &[&str] = &[
    "bool", "char", "char8_t", "char16_t", "char32_t", "double", "float", "int", "long", "short",
    "signed", "unsigned", "void", "wchar_t",
];

pub(super) fn is_accepted_form(error: Node, around: Node, source: &str) -> bool {
    is_in_type_of_typeid(around, source)
        || if error.is_missing() {
            is_accepted_missing_word(error, around, source)
        } else {
            has_accepted_shape(error, around) || has_accepted_text(error, around, source)
        }
}

fn is_accepted_missing_word(missing: Node, around: Node, source: &str) -> bool {
    match missing.kind() {
        "identifier" => is_class_instantiation(around),
        "field_identifier" => is_unnamed_bit_field(missing, around),
        "," => is_between_directives_in_enum(missing, around),
        ";" => is_macro_call_outside_functions(around) || is_list_of_case_labels(around, source),
        _ => false,
    }
}

/// `REGISTER(Camera, A)` on a line of its own at file or namespace scope, where a call can only be a macro that
/// declares something; not with a block or a lambda in its arguments.
fn is_macro_call_outside_functions(statement: Node) -> bool {
    let is_outside_functions = statement
        .parent()
        .is_some_and(|scope| matches!(scope.kind(), "translation_unit" | "declaration_list"));
    if statement.kind() != "expression_statement" || !is_outside_functions {
        return false;
    }
    ends_line_without_body(statement)
        && call_by_plain_name(statement)
            .and_then(|call| call.child_by_field_name("arguments"))
            .is_some_and(|arguments| {
                !descendants(arguments)
                    .any(|node| matches!(node.kind(), "compound_statement" | "lambda_expression"))
            })
}

/// `RESULTS(RESULT_CASE)` on a line of its own in the braces of a `switch`, also after a `case`: a list macro that
/// expands to `case` labels. Named in capitals, because a call in lower case in a function more often misses its `;`.
fn is_list_of_case_labels(statement: Node, source: &str) -> bool {
    if statement.kind() != "expression_statement" {
        return false;
    }
    let block = statement.parent().and_then(|parent| match parent.kind() {
        "case_statement" => parent.parent(),
        _ => Some(parent),
    });
    let in_switch = block
        .filter(|block| block.kind() == "compound_statement")
        .and_then(|block| block.parent())
        .is_some_and(|switch| switch.kind() == "switch_statement");
    let call = call_by_plain_name(statement);
    let named_in_capitals = call
        .and_then(|call| call.child_by_field_name("function"))
        .is_some_and(|name| is_named_in_capitals(&source[name.byte_range()]));
    let has_one_name = call
        .and_then(|call| call.child_by_field_name("arguments"))
        .is_some_and(|arguments| children_kinds(arguments) == ["(", "identifier", ")"]);
    in_switch && named_in_capitals && has_one_name && ends_line_without_body(statement)
}

fn is_named_in_capitals(name: &str) -> bool {
    name.chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A block after the statement would be the body of a test or a function that the macro opens.
fn ends_line_without_body(statement: Node) -> bool {
    next_code(statement).is_none_or(|next| {
        next.start_position().row > statement.end_position().row
            && next.kind() != "compound_statement"
    })
}

/// `enum {` `#define A ...` `#undef A` `}`: the grammar wants a `,` between two preprocessor lines in an enum. Only
/// where the enumerator before them has its `,`, so that a `,` that is really missing stays an error.
fn is_between_directives_in_enum(missing: Node, list: Node) -> bool {
    if list.kind() != "enumerator_list" || !next_code(missing).is_some_and(is_directive_line) {
        return false;
    }
    let mut before = std::iter::successors(missing.prev_sibling(), Node::prev_sibling)
        .filter(|sibling| sibling.kind() != "comment");
    before.next().is_some_and(is_directive_line)
        && before
            .find(|sibling| !is_directive_line(*sibling))
            .is_some_and(|node| matches!(node.kind(), "," | "{"))
}

fn is_directive_line(node: Node) -> bool {
    matches!(
        node.kind(),
        "preproc_def" | "preproc_function_def" | "preproc_call"
    )
}

fn has_accepted_shape(error: Node, around: Node) -> bool {
    is_initialized_bit_field(error, around)
        || is_using_pack(error, around)
        || is_pack_of_braced_values(error, around)
        || is_cast_to_decltype(error)
}

/// `decltype(S::m)(value)`: the type is read as an error before the value in parentheses, which is the leftmost
/// operand of what follows, as in `decltype(S::m)(value) + 1`.
fn is_cast_to_decltype(error: Node) -> bool {
    let first_operand = || {
        std::iter::successors(next_code(error), |value| {
            if value.kind() == "binary_expression" {
                value.child(0)
            } else {
                None
            }
        })
        .last()
    };
    children_kinds(error) == ["decltype"]
        && error.child(0).is_some_and(|child| child.is_named())
        && first_operand().is_some_and(|value| value.kind() == "parenthesized_expression")
}

fn has_accepted_text(error: Node, around: Node, source: &str) -> bool {
    is_declaration_in_arguments(error, around, source)
        || is_operator_name_in_call(error, around, source)
        || is_scope_after_typename(error, around, source)
}

/// `template class S<int>;`: what to declare is missing.
fn is_class_instantiation(instantiation: Node) -> bool {
    let class = instantiation
        .child_by_field_name("type")
        .filter(|_| instantiation.kind() == "template_instantiation")
        .filter(|class| class.child_by_field_name("body").is_none())
        .filter(|class| {
            matches!(
                class.kind(),
                "class_specifier" | "struct_specifier" | "union_specifier"
            )
        });
    class
        .and_then(|class| class.child_by_field_name("name"))
        .is_some_and(|name| descendants(name).any(|node| node.kind() == "template_argument_list"))
}

/// `unsigned : 0;`
fn is_unnamed_bit_field(missing: Node, field: Node) -> bool {
    field.kind() == "field_declaration" && next_code(missing).is_some_and(is_literal_width)
}

/// `unsigned a : 3 = 1;`: the width is read as an error.
fn is_initialized_bit_field(error: Node, field: Node) -> bool {
    field.kind() == "field_declaration"
        && children_kinds(error) == ["bitfield_clause"]
        && error.child(0).is_some_and(is_literal_width)
        && is_previous_code(error, "field_identifier")
        && next_code(error).is_some_and(|value| matches!(value.kind(), "=" | "initializer_list"))
}

/// With another width it can be a member after a label that is a macro: `signals: Foo& changed();`.
fn is_literal_width(width: Node) -> bool {
    width.kind() == "bitfield_clause" && children_kinds(width) == [":", "number_literal"]
}

/// `using T::operator()...;`
fn is_using_pack(error: Node, using: Node) -> bool {
    using.kind() == "using_declaration"
        && children_kinds(error) == ["..."]
        && is_previous_code(error, "qualified_identifier")
        && is_next_code(error, ";")
}

/// `items{{p}...}`, `f({p}...)`: the `...` after a value in braces.
fn is_pack_of_braced_values(error: Node, list: Node) -> bool {
    matches!(list.kind(), "initializer_list" | "argument_list")
        && children_kinds(error) == ["..."]
        && is_previous_code(error, "initializer_list")
        && next_code(error).is_some_and(|next| matches!(next.kind(), "," | "}" | ")"))
}

/// `TEXT_OF(bool flag)`, `va_arg(list, int)`: a declaration, or a type next to a name, among the arguments of what can
/// be a macro. Only words and commas between them, so no code can hide in the error. A type alone, as in `f(int)` or
/// `f(int, int)`, is more often a call written wrong.
fn is_declaration_in_arguments(error: Node, around: Node, source: &str) -> bool {
    if !is_in_arguments_of_possible_macro(around, source) {
        return false;
    }
    let children = code_children(error);
    let neighbours = [previous_code(error), next_code(error)];
    // A comma deeper down, in an error inside the error, could stand between code.
    let has_only_words = children.iter().all(|child| {
        child.kind() == ","
            || std::iter::once(*child)
                .chain(descendants(*child))
                .all(is_part_of_words)
    });
    !children.is_empty()
        && has_name(&children, &neighbours)
        && has_commas_only_between_words(&children, &neighbours)
        && has_only_words
}

fn is_part_of_words(node: Node) -> bool {
    is_word_or_group(node) || matches!(node.kind(), "::" | "comment")
}

fn is_word_or_group(node: Node) -> bool {
    node.child_count() > 0 || is_word(node)
}

/// Without commas, more than one child or a word next to them: `bool flag`; with commas, a name that goes with a
/// type: `list, int`.
fn has_name(children: &[Node], neighbours: &[Option<Node>; 2]) -> bool {
    let has_word_next = neighbours.iter().flatten().any(|node| is_word(*node));
    if !children.iter().any(|child| child.kind() == ",") {
        return children.len() > 1 || has_word_next;
    }
    let is_name = |node: &Node| node.kind() == "identifier";
    let words = children.iter().filter(|child| is_word(**child)).count();
    neighbours.iter().flatten().any(is_name)
        || children.iter().any(is_name) && (words > 1 || has_word_next)
}

/// Each `,` stands between two words or groups of them: `f(a,, b)`, `f(int,)` and `f(std::, int)` stay errors.
fn has_commas_only_between_words(children: &[Node], neighbours: &[Option<Node>; 2]) -> bool {
    children
        .iter()
        .enumerate()
        .filter(|(_, child)| child.kind() == ",")
        .all(|(at, _)| {
            let before = at
                .checked_sub(1)
                .map_or(neighbours[0], |before| Some(children[before]));
            let after = children.get(at + 1).copied().or(neighbours[1]);
            before.is_some_and(is_word_or_group) && after.is_some_and(is_word_or_group)
        })
}

/// `around` is the argument list of a call by a plain name, or an expression in it.
fn is_in_arguments_of_possible_macro(around: Node, source: &str) -> bool {
    let arguments = if around.kind() == "binary_expression" {
        around.parent()
    } else {
        Some(around)
    };
    // `typeid` takes a type, not a declaration, and is never a macro.
    arguments
        .filter(|arguments| arguments.kind() == "argument_list")
        .and_then(|arguments| arguments.parent())
        .and_then(|call| call.child_by_field_name("function"))
        .is_some_and(|name| name.kind() == "identifier" && &source[name.byte_range()] != "typeid")
}

fn is_word(node: Node) -> bool {
    matches!(
        node.kind(),
        "identifier"
            | "type_identifier"
            | "namespace_identifier"
            | "qualified_identifier"
            | "primitive_type"
    )
}

/// What the tree shows as a call has something between the name and the arguments.
pub(super) fn has_unread_callee(call: Node) -> bool {
    if call.kind() != "call_expression" || !call.has_error() {
        return false;
    }
    let mut cursor = call.walk();
    call.children(&mut cursor).any(|child| child.is_error())
}

/// `s.operator+(1)`: read as the call `s(1)`.
fn is_operator_name_in_call(error: Node, call: Node, source: &str) -> bool {
    call.kind() == "call_expression"
        && is_next_code(error, "argument_list")
        && names_operator(&source[error.byte_range()])
}

fn names_operator(member: &str) -> bool {
    let name = member
        .strip_prefix("->")
        .or_else(|| member.strip_prefix('.'));
    let Some((scope, operator)) = name.and_then(|name| name.rsplit_once("operator")) else {
        return false;
    };
    let scope = scope.trim();
    let is_in_scope = |c: char| {
        c.is_alphanumeric() || c.is_whitespace() || matches!(c, '_' | ':' | '<' | '>' | ',')
    };
    (scope.is_empty() || scope.ends_with("::") && scope.chars().all(is_in_scope))
        && CALLABLE_OPERATORS.contains(&operator.trim())
}

/// `typename T::type{}`: `typename` is read as the scope and `T` as an error.
fn is_scope_after_typename(error: Node, qualified: Node, source: &str) -> bool {
    qualified.kind() == "qualified_identifier"
        && children_kinds(error) == ["identifier"]
        && qualified
            .child_by_field_name("scope")
            .is_some_and(|scope| &source[scope.byte_range()] == "typename")
        && qualified.parent().is_some_and(|value| {
            matches!(
                value.kind(),
                "call_expression" | "compound_literal_expression"
            )
        })
}

/// `typeid(int)`, `typeid(const S*)`: the type is read as an expression.
fn is_in_type_of_typeid(around: Node, source: &str) -> bool {
    let arguments = std::iter::successors(Some(around), Node::parent)
        .take(DEEPEST_ERROR_IN_TYPEID)
        .find(|around| around.kind() == "argument_list");
    arguments.is_some_and(|arguments| {
        has_parent_of_kind(arguments, "call_expression")
            && arguments
                .prev_sibling()
                .is_some_and(|function| &source[function.byte_range()] == "typeid")
            && is_simple_type(&source[arguments.byte_range()])
    })
}

fn is_simple_type(in_parentheses: &str) -> bool {
    let text = in_parentheses
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    // `&&` would count as a boolean operator.
    let Some(text) = text.filter(|text| !text.contains("&&")) else {
        return false;
    };
    let is_mark = |c: char| c.is_whitespace() || matches!(c, '*' | '&');
    let words: Vec<&str> = text
        .trim_end_matches(is_mark)
        .split_whitespace()
        .filter(|word| !matches!(*word, "const" | "volatile"))
        .collect();
    let is_name = |word: &str| {
        word.trim_start_matches("::").split("::").all(|part| {
            part.starts_with(|c: char| c.is_alphabetic() || c == '_')
                && part.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    };
    match words[..] {
        [] => false,
        [name] => is_name(name),
        _ => words.iter().all(|word| BUILTIN_TYPE_WORDS.contains(word)),
    }
}

fn next_code(node: Node) -> Option<Node> {
    std::iter::successors(node.next_sibling(), Node::next_sibling)
        .find(|sibling| sibling.kind() != "comment")
}

fn is_next_code(node: Node, kind: &str) -> bool {
    next_code(node).is_some_and(|next| next.kind() == kind)
}

fn previous_code(node: Node) -> Option<Node> {
    std::iter::successors(node.prev_sibling(), Node::prev_sibling)
        .find(|sibling| sibling.kind() != "comment")
}

fn is_previous_code(node: Node, kind: &str) -> bool {
    previous_code(node).is_some_and(|previous| previous.kind() == kind)
}

pub(super) fn children_kinds<'tree>(node: Node<'tree>) -> Vec<&'tree str> {
    code_children(node)
        .iter()
        .map(|child| child.kind())
        .collect()
}

fn code_children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .collect()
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
    fn an_explicit_instantiation_is_not_a_parse_error() {
        assert_errors(
            &[
                "template class S<int>;",
                "template struct n::S<int, char>;",
                "template class S<int (*)(int)>;",
                "template union S<int>;",
                "template class __declspec(dllexport) S<int>;",
                "namespace n { template class S<int>; }",
            ],
            false,
        );
        assert_errors(
            &[
                "template class S;",
                "template class;",
                "template class alignas(A<int>) S;",
            ],
            true,
        );
    }

    #[test]
    fn a_bit_field_is_not_a_parse_error() {
        assert_errors(
            &[
                "struct S { unsigned a : 3 = 1; };",
                "struct S { unsigned a : 3 {1}; };",
                "struct S { const unsigned a : 3 = 1; };",
                "struct S { E a : 3 = E::A; };",
                "struct S { unsigned : 0; };",
                "struct S { n::E : 0; };",
                "struct S { unsigned : 3, : 0; };",
                "struct S { unsigned a /*c*/ : 3 = 1; };",
                "struct S { unsigned a : 3 /*c*/ = 1; };",
                "struct S { unsigned a : 3 // c\n{1}; };",
            ],
            false,
        );
        assert_errors(
            &[
                "struct S { unsigned a : = 1; };",
                "struct S { unsigned a : 3 3 = 1; };",
                "struct S { : 0; };",
                "struct S { signals: Foo* exit(); };",
                "struct S { signals: Foo& changed(); };",
                "struct S { PUBLIC: A&& g(); };",
                "struct S { PUBLIC: ~S(); };",
                "struct S { Q_OBJECT PUBLIC: Foo* exit() {}; };",
                "struct S { Q_OBJECT PUBLIC: ~S() {}; };",
                "struct S { Q_OBJECT PUBLIC: S() {}; };",
                "struct S { Q_OBJECT PUBLIC: Foo& f() {}; };",
                "struct S { PUBLIC: ~S() = default; };",
                "struct S { PUBLIC: B* p = f(); };",
                "struct S { unsigned :; };",
            ],
            true,
        );
    }

    #[test]
    fn a_using_declaration_of_a_pack_is_not_a_parse_error() {
        assert_errors(
            &[
                "template <class... T> struct O : T... { using T::operator()...; };",
                "template <class... T> struct O : T... { using T::g...; };",
                "template <class... T> struct O : T... { using T::g /*c*/ ...; };",
            ],
            false,
        );
        assert_errors(
            &[
                "struct O : T { using T::x ... ...; };",
                "struct O : T { using ...; };",
            ],
            true,
        );
    }

    #[test]
    fn a_pack_of_values_in_braces_is_not_a_parse_error() {
        let member = "struct Item { int value; };\ntemplate <class... P> struct Holder {\n  \
                      Holder(P... p) : items{{p}...} {}\n  Item items[sizeof...(P)];\n};";
        let local = "struct Item { int value; };\ntemplate <class... P> int count(P... p) {\n  \
                     Item items[]{{p}..., {0}};\n  return sizeof items;\n}";
        let commented = local.replace("{p}..., {0}", "{p} /* each */ ...");
        let call = "struct Item { int value; };\nint f(Item a, Item b) { return a.value + b.value; }\n\
                    template <class... P> int h(P... p) { return f({p}...); }";
        assert_errors(&[member, local, &commented, call], false);
        assert_errors(
            &[
                "int f() { int a[]{{1}... ...}; return 0; }",
                "int f() { int a[]{...}; return 0; }",
            ],
            true,
        );
    }

    #[test]
    fn a_macro_call_outside_functions_without_a_semicolon_is_not_a_parse_error() {
        let register = "template <typename T>\nstruct Traits;\nenum class Kind { A, B };\n\
                        struct Camera {};\nstruct Light {};\n\
                        #define REGISTER(Type, Value) \\\n  template <> \\\n  struct Traits<Type> { \\\n    \
                        static constexpr Kind value = Kind::Value; \\\n  };\n";
        let accepted = [
            format!(
                "{register}// Metadata\nREGISTER(Camera, A)\nREGISTER(Light, B)\n\nint g() {{ return 2; }}"
            ),
            format!("namespace n {{\n{register}REGISTER(Camera, A)\n}}"),
        ];
        assert_errors(&accepted.each_ref().map(String::as_str), false);
        assert_errors(
            &[
                "int x = 1\nint g() { return 2; }",
                "int g() { f(1)\n return 2; }",
                "REGISTER([] { return 1; })\nint g() { return 2; }",
                "REGISTER(Camera, A) int g() { return 2; }",
                "#define DECLARE(type, name) type name;\nstruct S {\n  DECLARE(int, x)\n  int y;\n};",
            ],
            true,
        );
    }

    #[test]
    fn a_list_macro_of_case_labels_is_not_a_parse_error() {
        assert_errors(
            &[
                "#define RESULTS(X) X(OK, 0, \"no error\") X(FAILED, -1, \"failed\")\n\
               enum { OK = 0, FAILED = -1 };\nconst char* text(int result) {\n  switch (result) {\n\
               #define RESULT_CASE(name, number, text) \\\n  case name: \\\n    return #name \": \" text;\n    \
               RESULTS(RESULT_CASE)\n#undef RESULT_CASE\n    default:\n      return \"unknown\";\n  }\n}",
                "#define RESULTS(X) X(OK) X(FAILED)\n#define RESULT_CASE(name) case name: return #name;\n\
                 enum { NONE, OK, FAILED };\nconst char* text(int result) {\n  switch (result) {\n    \
                 case NONE: return \"none\";\n    RESULTS(RESULT_CASE)\n    default: return \"unknown\";\n  }\n}",
            ],
            false,
        );
        assert_errors(
            &[
                "int f(int a) { switch (a) { case 1: G(a) return 1; } return 0; }",
                "int f(int a) {\n  G(a)\n  return 1;\n}",
                "int f(int a) { switch (a) {\n  G(a + 1)\n  default: return 0; } }",
                "int f(int a) { switch (a) {\n  g(a)\n  default: return 0; } }",
            ],
            true,
        );
    }

    #[test]
    fn a_type_among_the_arguments_of_a_macro_is_not_a_parse_error() {
        assert_errors(
            &["#include <cstdarg>\n#include <cstdint>\n\
               #define NEW_ARRAY(category, type, count) new type[count]\n\
               #define SIZE_OF(type, count) (sizeof(type) * count)\n\
               std::uint8_t* make(int n) { return NEW_ARRAY(Font, uint8_t, n); }\n\
               int sum(int count, ...) {\n  va_list args;\n  va_start(args, count);\n  \
               int total = va_arg(args, int);\n  va_end(args);\n  return total;\n}\n\
               unsigned long size(int n) { return SIZE_OF(unsigned long, n); }"],
            false,
        );
        assert_errors(
            &[
                "int g() { return f(int, int); }",
                "int g() { return f(int, 3); }",
                "int g() { return f(int,); }",
                "int g(int x) { return f(x,, x); }",
                "int g() { return f(, int); }",
            ],
            true,
        );
    }

    #[test]
    fn a_cast_to_a_decltype_is_not_a_parse_error() {
        assert_errors(
            &["struct Holder { long number; };\nlong make(int n) {\n  \
               auto a = decltype(Holder::number)(n);\n  long b = decltype(Holder::number)(n) + 1 + 2;\n  \
               Holder h{.number = decltype(Holder::number)(n)};\n  \
               return a + b + h.number + decltype(a) /* cast */ (2);\n}"],
            false,
        );
        assert_errors(
            &[
                "struct Holder { long number; };\nlong make() { return decltype(Holder::number); }",
                "long make(long n) { return decltype(n) + (n); }",
                "long make(long n) { return decltype(n) * (n) + 1; }",
            ],
            true,
        );
    }

    #[test]
    fn preprocessor_lines_in_an_enum_are_not_a_parse_error() {
        assert_errors(
            &["enum E {\n  FIRST,\n#define NAME 1\n#undef NAME\n};\nint g() { return 2; }"],
            false,
        );
        assert_errors(
            &["enum E {\n  FIRST\n#define NAME 1\n#undef NAME\n  SECOND\n};"],
            true,
        );
    }

    #[test]
    fn a_declaration_as_the_argument_of_a_macro_is_not_a_parse_error() {
        let with_macro = |code: &str| format!("#define TEXT_OF(...) #__VA_ARGS__\n{code}");
        let accepted = [
            "const char* a = TEXT_OF(bool flag);",
            "const char* a = TEXT_OF(f(int count));",
            "const char* a = TEXT_OF(f(unsigned long count));",
            "const char* a = TEXT_OF(f(Name value));",
            "const char* a = TEXT_OF(f(n::Name value));",
            "const char* a = TEXT_OF(f(const Name& value));",
            "const char* a = TEXT_OF(f(Name* value, int other));",
            "int h() { return sizeof(TEXT_OF(bool flag)); }",
        ]
        .map(with_macro);
        assert_errors(&accepted.each_ref().map(String::as_str), false);
        let rejected = [
            "const char* a = TEXT_OF(if (a) { abort(); });",
            "const char* a = TEXT_OF(name @ other);",
            "const char* a = TEXT_OF(f(int /* count */));",
            "const char* a = TEXT_OF({Name value});",
            "int g() { return obj.f(Name value); }",
            "int g() { return typeid(Name value); }",
        ]
        .map(with_macro);
        assert_errors(&rejected.each_ref().map(String::as_str), true);
    }

    #[test]
    fn a_call_of_an_operator_by_its_name_is_not_a_parse_error() {
        assert_errors(
            &[
                "int x = s.operator+(1);",
                "int x = s->operator()(1);",
                "int x = s.operator<(1);",
                "int x = s.operator[](1);",
                "int x = s.operator->();",
                "int x = s.operator<=>(o);",
                "int x = s . operator + (1);",
                "int x = a()->operator+(1);",
                "void f() { this->operator=(o); }",
                "void f() { return s.operator+(1).operator-(2); }",
                "int x = s.B::operator=(o);",
                "int x = s.my_operator::operator+(1);",
                "int x = s.B :: operator+(1);",
                "void f() { this->T<int>::operator=(x); }",
                "int x = s.operator() /*c*/ (1);",
            ],
            false,
        );
        assert_errors(
            &[
                "int x = s.operator(1);",
                "int x = .operator+(1);",
                "int x = s.operator+ +(1);",
            ],
            true,
        );
    }

    #[test]
    fn a_value_of_a_dependent_type_is_not_a_parse_error() {
        assert_errors(
            &[
                "auto b = typename T::type{};",
                "auto b = typename T::type(a, 1);",
                "void f() { return typename T::type{a, b}; }",
                "void f() { auto a = typename n::T<int>::type{}; }",
                "void f() { return typename std::decay_t<T>::type(a); }",
            ],
            false,
        );
        assert_errors(
            &[
                "auto b = typename T U::type{};",
                "auto b = other T::type{};",
                "auto b = typename T{};",
            ],
            true,
        );
    }

    #[test]
    fn a_type_in_typeid_is_not_a_parse_error() {
        assert_errors(
            &[
                "auto& t = typeid(int);",
                "auto& t = typeid(unsigned long long);",
                "auto& t = typeid(const int*);",
                "auto& t = typeid(const int&);",
                "auto& t = typeid(S*);",
                "auto& t = typeid(S**);",
                "auto& t = typeid(::n::S*);",
                "auto& t = typeid(const S);",
                "auto& t = typeid(n::S*);",
                "auto t = typeid(int).name();",
                "void f() { if (typeid(a) == typeid(int)) { g(); } }",
            ],
            false,
        );
        assert_errors(
            &[
                "auto& t = typeid(= =);",
                "auto& t = typeid(a b);",
                "auto t = foo(int);",
                "auto t = foo(S*);",
                "auto& t = typeid(S /);",
                "auto& t = typeid(S&&);",
                "auto& t = typeid(123 *);",
                "auto& t = typeid(const 5);",
                "auto& t = typeid(a::::b *);",
                "auto& t = typeid(a() int);",
                "auto& t = typeid(a int);",
                "auto& t = typeid(a * b int);",
                "auto& t = typeid(exit(1) *);",
                "auto& t = typeid(unsigned int(A, B));",
                "auto& t = typeid(long long(exit));",
                "auto& t = typeid(const *);",
            ],
            true,
        );
    }
}
