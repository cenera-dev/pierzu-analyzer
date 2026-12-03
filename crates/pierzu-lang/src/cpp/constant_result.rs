//! C++ functions whose body is one constant result, and the reasons a function can have one on purpose.

use super::Cpp;
use super::names::{Names, parameter_list};
use crate::Language;
use crate::walk::{child_of_kind, descendants, has_named_code_child, only_named_code_child};
use tree_sitter::Node;

pub(super) fn returns_only_a_constant(function: Node, source: &str) -> bool {
    function
        .child_by_field_name("body")
        .and_then(|body| only_named_code_child(body, is_comment))
        .filter(|statement| statement.kind() == "return_statement")
        .and_then(|statement| only_named_code_child(statement, is_comment))
        .is_some_and(|value| is_constant(value, source))
}

/// A method of a class with a base class can override a virtual method without saying so. A member defined
/// outside its class (`Cart::count`; the text does not tell a class from a namespace) can be declared `virtual` in
/// another file. An explicit specialization (`template <>`) returns a constant for each type on purpose. Foreign code
/// sets the signature of `main` and of a function in `extern "C"`.
pub(super) fn may_return_a_constant_on_purpose(function: Node, source: &str) -> bool {
    let mut cursor = function.walk();
    let has_specifier = function
        .children(&mut cursor)
        .any(|child| match child.kind() {
            "virtual" => true,
            "type_qualifier" => child
                .child(0)
                .is_some_and(|keyword| matches!(keyword.kind(), "constexpr" | "consteval")),
            _ => false,
        });
    let written_name = function
        .child_by_field_name("declarator")
        .and_then(|declarator| Names::new(source).declarator_name(declarator))
        .map(|(path, _)| path);
    let is_qualified_or_main = written_name.is_some_and(|path| path.len() > 1 || path == ["main"]);
    has_specifier
        || is_qualified_or_main
        || has_virtual_specifier(function, source)
        || is_in_derived_class(function)
        || is_explicit_specialization(function)
        || std::iter::successors(function.parent(), Node::parent)
            .any(|node| node.kind() == "linkage_specification")
}

/// `[[maybe_unused]]`, before or after the name, says that the body does not read it.
pub(super) fn name_of_parameter_to_read<'source>(
    parameter: Node,
    source: &'source str,
) -> Option<&'source str> {
    let unused_on_purpose = descendants(parameter).any(|node| {
        node.kind() == "attribute_declaration" && source[node.byte_range()].contains("maybe_unused")
    });
    if unused_on_purpose {
        return None;
    }
    let declarator = parameter.child_by_field_name("declarator")?;
    let (_, name) = Names::new(source).declarator_name(declarator)?;
    (name.kind() == "identifier").then(|| &source[name.byte_range()])
}

fn is_comment(node: Node) -> bool {
    Cpp.is_comment(node)
}

fn is_constant(value: Node, source: &str) -> bool {
    let is_empty_list =
        |list: Node| list.kind() == "initializer_list" && !has_named_code_child(list, is_comment);
    match value.kind() {
        "number_literal" => !source[value.byte_range()].starts_with('-'),
        "string_literal" | "raw_string_literal" | "char_literal" | "true" | "false" | "null" => {
            true
        }
        "initializer_list" => is_empty_list(value),
        "compound_literal_expression" => value
            .child_by_field_name("value")
            .is_some_and(is_empty_list),
        _ => false,
    }
}

fn has_virtual_specifier(function: Node, source: &str) -> bool {
    parameter_list(function, source)
        .and_then(|list| list.parent())
        .is_some_and(|declarator| child_of_kind(declarator, "virtual_specifier").is_some())
}

fn is_in_derived_class(function: Node) -> bool {
    std::iter::successors(function.parent(), Node::parent)
        .find(|node| !node.kind().starts_with("preproc_") && node.kind() != "template_declaration")
        .filter(|members| members.kind() == "field_declaration_list")
        .and_then(|members| members.parent())
        .is_some_and(|class| child_of_kind(class, "base_class_clause").is_some())
}

fn is_explicit_specialization(function: Node) -> bool {
    function
        .parent()
        .filter(|template| template.kind() == "template_declaration")
        .and_then(|template| template.child_by_field_name("parameters"))
        .is_some_and(|parameters| parameters.named_child_count() == 0)
}
