//! Function units of a C++ file and their qualified names.

use super::names::Names;
use super::test_code::{is_block_test, is_test_macro_function};
use crate::walk::{Visit, child_of_kind, qualified, walk_scopes};
use pierzu_core::{ParsedFile, Unit};
use tree_sitter::Node;

const ANONYMOUS: &str = "(anonymous)";

/// Every `function_definition` with a body: free functions, methods in and out of their class, constructors,
/// destructors, operators, templates, methods of nested and local classes. Lambdas are part of their function.
pub(super) fn function_units(file: &ParsedFile) -> Vec<Unit> {
    let names = Names::new(file.source());
    let mut units = Vec::new();
    walk_scopes(file.tree().root_node(), Vec::new(), |node, scope| {
        let field = |name| node.child_by_field_name(name);
        match node.kind() {
            "function_definition" if is_test_macro_function(node, file.source()) => Visit::skip(),
            "function_definition" => {
                // A constructor's function-try-block (`S() try : x(0) {} catch (...) {}`) is a `try_statement`
                // child, not the `body` field.
                let body = field("body").or_else(|| child_of_kind(node, "try_statement"));
                let (Some(body), Some(declarator)) = (body, field("declarator")) else {
                    return Visit::skip();
                };
                let Some((path, name_node)) = names.declarator_name(declarator) else {
                    return Visit::descend(body);
                };
                let path = without_repeated_scope(scope, path);
                units.push(Unit::function(
                    qualified(scope, &path.join("::")),
                    outermost_template(node),
                    node,
                    name_node,
                ));
                Visit::enter(path, body)
            }
            "namespace_definition" | "class_specifier" | "struct_specifier" | "union_specifier" => {
                named_scope(node, &names)
            }
            "compound_statement" if is_block_test(node, file.source()) => Visit::skip(),
            _ => Visit::descend(node),
        }
    });
    units
}

/// The names that a namespace, class, struct or union adds for what its body holds.
pub(super) fn named_scope<'tree>(node: Node<'tree>, names: &Names) -> Visit<'tree> {
    Visit {
        scope: node.child_by_field_name("name").map_or_else(
            || vec![ANONYMOUS.to_string()],
            |name| names.scope_path(name),
        ),
        inside: node.child_by_field_name("body"),
    }
}

/// A function template's unit starts at its `template <...>` line, however many levels there are.
pub(super) fn outermost_template(node: Node) -> Node {
    let mut start = node;
    while let Some(parent) = start
        .parent()
        .filter(|parent| parent.kind() == "template_declaration")
    {
        start = parent;
    }
    start
}

/// `void geo::Rect::f() {}` written inside `namespace geo` is `geo::Rect::f`, not `geo::geo::Rect::f`.
fn without_repeated_scope(scope: &[String], mut path: Vec<String>) -> Vec<String> {
    let repeated = (1..path.len())
        .rev()
        .find(|&count| scope.ends_with(&path[..count]))
        .unwrap_or(0);
    path.drain(..repeated);
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_written_again_is_not_repeated() {
        let scope = vec!["geo".to_string()];
        let path = |parts: &[&str]| {
            parts
                .iter()
                .map(|part| part.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            without_repeated_scope(&scope, path(&["geo", "Rect", "f"])),
            path(&["Rect", "f"])
        );
        assert_eq!(
            without_repeated_scope(&scope, path(&["Rect", "f"])),
            path(&["Rect", "f"])
        );
        assert_eq!(
            without_repeated_scope(&scope, path(&["geo"])),
            path(&["geo"])
        );
    }
}
