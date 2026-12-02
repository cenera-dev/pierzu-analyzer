//! Small valid forms where one word confuses the grammar, which reads everything around it as it is.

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
    if is_in_type_of_typeid(around, source) {
        return true;
    }
    if error.is_missing() {
        return match error.kind() {
            "identifier" => is_class_instantiation(around),
            "field_identifier" => is_unnamed_bit_field(error, around),
            _ => false,
        };
    }
    is_initialized_bit_field(error, around)
        || is_using_pack(error, around)
        || is_pack_of_braced_values(error, around)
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

fn is_previous_code(node: Node, kind: &str) -> bool {
    std::iter::successors(node.prev_sibling(), Node::prev_sibling)
        .find(|sibling| sibling.kind() != "comment")
        .is_some_and(|previous| previous.kind() == kind)
}

pub(super) fn children_kinds<'tree>(node: Node<'tree>) -> Vec<&'tree str> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .map(|child| child.kind())
        .filter(|kind| *kind != "comment")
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
