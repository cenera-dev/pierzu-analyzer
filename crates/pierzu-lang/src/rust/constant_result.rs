//! Rust functions whose body is one constant result, and the reasons a function can have one on purpose.

use super::Rust;
use super::attributes::{attribute_items_above, attribute_of, path_and_arguments};
use super::suppressions::lints_in;
use super::syntax::owner_item;
use crate::Language;
use crate::walk::{child_of_kind, has_named_code_child, only_named_code_child};
use tree_sitter::Node;

pub(super) fn returns_only_a_constant(function: Node, source: &str) -> bool {
    function
        .child_by_field_name("body")
        .and_then(|body| only_named_code_child(body, is_comment))
        .and_then(returned_value)
        .is_some_and(|value| is_constant(value, source))
}

/// An `extern` function has a signature that foreign code sets, as a trait sets the signature of its methods.
pub(super) fn may_return_a_constant_on_purpose(function: Node, source: &str) -> bool {
    let impl_block = owner_item(function).filter(|owner| owner.kind() == "impl_item");
    is_trait_method(function)
        || has_modifier(function, &["const", "extern_modifier"])
        || [Some(function), impl_block]
            .into_iter()
            .flatten()
            .any(|item| allows_unused_variables(item, source))
}

pub(super) fn is_trait_method(function: Node) -> bool {
    owner_item(function).is_some_and(|owner| match owner.kind() {
        "trait_item" => true,
        "impl_item" => owner.child_by_field_name("trait").is_some(),
        _ => false,
    })
}

pub(super) fn name_of_parameter_to_read<'source>(
    parameter: Node,
    source: &'source str,
) -> Option<&'source str> {
    let pattern = parameter.child_by_field_name("pattern")?;
    let name = &source[pattern.byte_range()];
    (pattern.kind() == "identifier" && !name.starts_with('_')).then_some(name)
}

fn is_comment(node: Node) -> bool {
    Rust.is_comment(node)
}

fn returned_value(statement: Node) -> Option<Node> {
    match statement.kind() {
        "expression_statement" => statement
            .named_child(0)
            .filter(|expression| expression.kind() == "return_expression")
            .and_then(|returned| returned.named_child(0)),
        "return_expression" => statement.named_child(0),
        _ => Some(statement),
    }
}

fn is_constant(value: Node, source: &str) -> bool {
    match value.kind() {
        "identifier" => &source[value.byte_range()] == "None",
        "struct_expression" => value
            .child_by_field_name("body")
            .is_some_and(|fields| !has_named_code_child(fields, is_comment)),
        "call_expression" => is_constant_call(value, source),
        _ => is_literal(value),
    }
}

pub(super) fn is_literal(value: Node) -> bool {
    matches!(
        value.kind(),
        "integer_literal"
            | "float_literal"
            | "string_literal"
            | "raw_string_literal"
            | "char_literal"
            | "boolean_literal"
    )
}

/// `Ok(())`, `Ok(<literal>)`, `T::default()`, `Vec::new()`, `String::new()`.
fn is_constant_call(call: Node, source: &str) -> bool {
    let (Some(callee), Some(arguments)) = (
        call.child_by_field_name("function"),
        call.child_by_field_name("arguments"),
    ) else {
        return false;
    };
    let text = |node: Node| &source[node.byte_range()];
    match callee.kind() {
        "identifier" => {
            text(callee) == "Ok"
                && only_named_code_child(arguments, is_comment).is_some_and(|argument| {
                    argument.kind() == "unit_expression" || is_literal(argument)
                })
        }
        "scoped_identifier" if !has_named_code_child(arguments, is_comment) => {
            let name = callee.child_by_field_name("name").map(text);
            let Some(path) = callee
                .child_by_field_name("path")
                .map(|path| text(path.child_by_field_name("type").unwrap_or(path)))
            else {
                return false;
            };
            match name {
                Some("default") => names_a_type(path),
                Some("new") => matches!(path, "Vec" | "String"),
                _ => false,
            }
        }
        _ => false,
    }
}

/// `T`, `Self`, `std::string::String`, `<T as Default>`; not a module such as `config`, whose `default()` can
/// read anything.
fn names_a_type(path: &str) -> bool {
    let last_segment = path.rsplit("::").next().unwrap_or(path);
    last_segment.starts_with(|first: char| first.is_uppercase() || first == '<')
}

fn has_modifier(function: Node, kinds: &[&str]) -> bool {
    child_of_kind(function, "function_modifiers").is_some_and(|modifiers| {
        let mut cursor = modifiers.walk();
        modifiers
            .children(&mut cursor)
            .any(|modifier| kinds.contains(&modifier.kind()))
    })
}

/// `#[allow(unused_variables)]`, `#[expect(unused)]`: the author knows that the function ignores its input.
fn allows_unused_variables(item: Node, source: &str) -> bool {
    attribute_items_above(item)
        .filter_map(attribute_of)
        .filter_map(|attribute| path_and_arguments(attribute, source))
        .flat_map(|(path, arguments)| lints_in(path, arguments, source))
        .any(|lint| matches!(lint.as_str(), "unused" | "unused_variables"))
}
