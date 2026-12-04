//! The non-const overload of a member function that calls its const overload and removes `const` from the result:
//! `T& at(i) { return const_cast<T&>(std::as_const(*this).at(i)); }`.

use super::names::{Names, parameter_list};
use crate::walk::eq_ignoring_whitespace;
use tree_sitter::Node;

const AS_CONST: [&str; 3] = ["as_const", "std::as_const", "::std::as_const"];

/// Not in a lambda: there `*this` can be a copy the lambda holds (`[*this]`), and a reference into it dangles.
pub(super) fn removes_const_from_const_overload(cast: Node, source: &str) -> bool {
    let Some(called) = const_cast_operand(cast, source)
        .and_then(|operand| member_called_on_const_self(operand, source))
    else {
        return false;
    };
    std::iter::successors(cast.parent(), Node::parent)
        .find(|node| matches!(node.kind(), "function_definition" | "lambda_expression"))
        .filter(|function| function.kind() == "function_definition")
        .and_then(|function| non_const_function_name(function, source))
        .is_some_and(|name| name == called)
}

fn const_cast_operand<'tree>(cast: Node<'tree>, source: &str) -> Option<Node<'tree>> {
    if cast.kind() != "call_expression" {
        return None;
    }
    let callee = cast.child_by_field_name("function")?;
    if !is_template_named(callee, "const_cast", source) {
        return None;
    }
    only_argument(cast)
}

/// The name of the member that `operand` calls on `*this` seen as const: `name` for `.name(..)`, `operator[]` for
/// `[..]`.
fn member_called_on_const_self<'source>(
    operand: Node,
    source: &'source str,
) -> Option<&'source str> {
    match operand.kind() {
        "call_expression" => {
            let callee = operand.child_by_field_name("function")?;
            let field = callee.child_by_field_name("field")?;
            let is_member_call = callee.kind() == "field_expression"
                && callee.child_by_field_name("operator")?.kind() == "."
                && field.kind() == "field_identifier"
                && is_const_self(callee.child_by_field_name("argument")?, source);
            is_member_call.then(|| &source[field.byte_range()])
        }
        "subscript_expression" => {
            is_const_self(operand.child_by_field_name("argument")?, source).then_some("operator[]")
        }
        _ => None,
    }
}

/// `static_cast<const X&>(*this)` (also `X const&`) or `std::as_const(*this)`.
fn is_const_self(receiver: Node, source: &str) -> bool {
    let Some(callee) = receiver.child_by_field_name("function") else {
        return false;
    };
    let is_as_const = || {
        AS_CONST
            .iter()
            .any(|name| eq_ignoring_whitespace(&source[callee.byte_range()], name))
    };
    receiver.kind() == "call_expression"
        && only_argument(receiver).is_some_and(is_dereferenced_this)
        && (is_const_reference_cast(callee, source) || is_as_const())
}

fn is_dereferenced_this(node: Node) -> bool {
    node.kind() == "pointer_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "*")
        && node
            .child_by_field_name("argument")
            .is_some_and(|object| object.kind() == "this")
}

fn is_const_reference_cast(callee: Node, source: &str) -> bool {
    if !is_template_named(callee, "static_cast", source) {
        return false;
    }
    let Some(arguments) = callee.child_by_field_name("arguments") else {
        return false;
    };
    let mut cursor = arguments.walk();
    arguments.named_children(&mut cursor).any(|target| {
        target.kind() == "type_descriptor"
            && has_const_qualifier(target, source)
            && target
                .child_by_field_name("declarator")
                .is_some_and(|declarator| declarator.kind() == "abstract_reference_declarator")
    })
}

fn has_const_qualifier(node: Node, source: &str) -> bool {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .any(|part| part.kind() == "type_qualifier" && &source[part.byte_range()] == "const")
}

pub(super) fn is_template_named(callee: Node, name: &str, source: &str) -> bool {
    callee.kind() == "template_function"
        && callee
            .child_by_field_name("name")
            .is_some_and(|written| &source[written.byte_range()] == name)
}

/// The argument of a call with one argument, comments left out.
fn only_argument(call: Node) -> Option<Node> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let mut code = arguments
        .named_children(&mut cursor)
        .filter(|argument| argument.kind() != "comment");
    let only = code.next()?;
    code.next().is_none().then_some(only)
}

/// The function's own name (`operator[]` without spaces), unless `const` follows its parameters.
fn non_const_function_name(function: Node, source: &str) -> Option<String> {
    if has_const_qualifier(parameter_list(function, source)?.parent()?, source) {
        return None;
    }
    let (mut path, _) =
        Names::new(source).declarator_name(function.child_by_field_name("declarator")?)?;
    path.pop()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::descendants;
    use crate::{Cpp, parse_source};

    /// For each `const_cast` of `source`, in source order: whether it is skipped.
    fn skipped(source: &str) -> Vec<bool> {
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_owned()).unwrap();
        descendants(file.tree().root_node())
            .filter(|node| {
                node.kind() == "call_expression"
                    && file.source()[node.byte_range()].starts_with("const_cast")
            })
            .map(|cast| removes_const_from_const_overload(cast, file.source()))
            .collect()
    }

    fn in_shelf(members: &str) -> String {
        format!("#include <utility>\nstruct Shelf {{\n  Shelf* next;\n  {members}\n}};\n")
    }

    #[test]
    fn a_ref_qualified_non_const_overload_is_skipped() {
        let source = in_shelf(
            "const int& at(int i) const &;\n\
             int& at(int i) & { return const_cast<int&>(std::as_const(*this).at(i)); }",
        );
        assert_eq!(skipped(&source), [true]);
    }

    #[test]
    fn a_const_function_with_a_ref_qualifier_is_reported() {
        let source = in_shelf(
            "const int& at(int i) const &;\n\
             int& at(long i) const & { return const_cast<int&>(std::as_const(*this).at(int(i))); }",
        );
        assert_eq!(skipped(&source), [false]);
    }

    #[test]
    fn other_receivers_are_reported() {
        let source = in_shelf(
            "const int& at(int i) const;\n\
             int& at(int i) {\n\
               const_cast<int&>(static_cast<const Shelf*>(this)->at(i));\n\
               return const_cast<int&>(static_cast<const Shelf&>(*next).at(i));\n\
             }",
        );
        assert_eq!(skipped(&source), [false, false]);
    }

    #[test]
    fn only_the_innermost_function_counts() {
        let source = in_shelf(
            "const int& at(int i) const;\n\
             int& at(int i) {\n\
               auto copy = [*this]() -> int& { return const_cast<int&>(std::as_const(*this).at(0)); };\n\
               struct Local { int value = 0; const int& at(int) const { return value; } int& get() {\n\
                 return const_cast<int&>(std::as_const(*this).at(0)); } };\n\
               return copy();\n\
             }",
        );
        assert_eq!(skipped(&source), [false, false]);
    }
}
