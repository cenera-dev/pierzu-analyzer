//! Function units of a C++ file and their qualified names.

use crate::walk::{Visit, next_outside_subtree, qualified, walk_scopes};
use pierzu_core::{ParsedFile, Unit};
use tree_sitter::Node;

/// Bodies of these macros parse as functions named after the macro; they are test code, not units.
const TEST_MACROS: &[&str] = &[
    "TEST",
    "TEST_F",
    "TEST_P",
    "TYPED_TEST",
    "TYPED_TEST_P",
    "TEST_CASE",
    "TEST_CASE_METHOD",
    "SCENARIO",
    "TEMPLATE_TEST_CASE",
    "TEST_CASE_FIXTURE",
    "BOOST_AUTO_TEST_CASE",
    "BOOST_FIXTURE_TEST_CASE",
    "BOOST_DATA_TEST_CASE",
];

/// Catch2 / doctest macros written without a return type: `TEST_CASE("name") { ... }` parses as a call with a
/// MISSING `;` followed by a separate block (spec C1).
const BLOCK_TEST_MACROS: &[&str] = &[
    "TEST_CASE",
    "TEST_CASE_METHOD",
    "SCENARIO",
    "TEMPLATE_TEST_CASE",
    "TEST_CASE_FIXTURE",
    "SECTION",
    "SUBCASE",
];

const ANONYMOUS: &str = "(anonymous)";

/// Every `function_definition` with a body: free functions, methods in and out of their class, constructors,
/// destructors, operators, templates, methods of nested and local classes. Lambdas are part of their function.
pub(super) fn function_units(file: &ParsedFile) -> Vec<Unit> {
    let names = Names {
        source: file.source(),
    };
    let mut units = Vec::new();
    walk_scopes(file.tree().root_node(), Vec::new(), |node, scope| {
        let field = |name| node.child_by_field_name(name);
        match node.kind() {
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
                if is_test_macro(&path) {
                    return Visit::skip();
                }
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
                Visit {
                    scope: field("name").map_or_else(
                        || vec![ANONYMOUS.to_string()],
                        |name| names.scope_path(name),
                    ),
                    inside: field("body"),
                }
            }
            "compound_statement" if is_block_test(node, names.source) => Visit::skip(),
            _ => Visit::descend(node),
        }
    });
    units
}

fn is_test_macro(path: &[String]) -> bool {
    matches!(path, [name] if TEST_MACROS.contains(&name.as_str()))
}

/// The block of a Catch2 / doctest test: right after a statement that calls a block test macro and is missing
/// its `;`.
pub(super) fn is_block_test(block: Node, source: &str) -> bool {
    // The form always leaves a MISSING `;`, so blocks in error-free code are never tests and skip the sibling scan.
    if !block.parent().is_some_and(|parent| parent.has_error()) {
        return false;
    }
    let Some(statement) = block
        .prev_named_sibling()
        .filter(|statement| statement.kind() == "expression_statement")
    else {
        return false;
    };
    let missing_semicolon = statement
        .child(statement.child_count().saturating_sub(1))
        .is_some_and(|last| last.is_missing());
    let macro_name = statement
        .named_child(0)
        .filter(|call| call.kind() == "call_expression")
        .and_then(|call| call.child_by_field_name("function"))
        .filter(|name| name.kind() == "identifier");
    missing_semicolon
        && macro_name.is_some_and(|name| BLOCK_TEST_MACROS.contains(&&source[name.byte_range()]))
}

/// A function template's unit starts at its `template <...>` line (spec SZ-01), however many levels there are.
fn outermost_template(node: Node) -> Node {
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

struct Names<'a> {
    source: &'a str,
}

impl Names<'_> {
    /// The written name of a function declarator, as path parts (`Rect::twice` → `["Rect", "twice"]`), and the node
    /// of its last part. Pointer, reference and parenthesized declarators around the name are looked through.
    fn declarator_name<'tree>(&self, mut node: Node<'tree>) -> Option<(Vec<String>, Node<'tree>)> {
        let mut path = Vec::new();
        loop {
            match node.kind() {
                "function_declarator"
                | "pointer_declarator"
                | "reference_declarator"
                | "parenthesized_declarator"
                | "attributed_declarator" => {
                    node = node
                        .child_by_field_name("declarator")
                        .or_else(|| inner_declarator(node))?;
                }
                "qualified_identifier" => {
                    let name = node.child_by_field_name("name")?;
                    // `int (S::*pm())()`: `S::*` belongs to the pointer-to-member return type, not to `pm`.
                    if name.kind() != "pointer_type_declarator"
                        && let Some(scope) = node.child_by_field_name("scope")
                    {
                        path.extend(self.scope_path(scope));
                    }
                    node = name;
                }
                "pointer_type_declarator" => node = node.child_by_field_name("declarator")?,
                "template_function" => {
                    let name = node.child_by_field_name("name")?;
                    path.push(self.tokens(name, name.end_byte()));
                    return Some((path, name));
                }
                "operator_name" | "destructor_name" => {
                    path.push(self.tokens(node, node.end_byte()));
                    return Some((path, node));
                }
                // `operator const char*() const`: the name is everything before the parameter list.
                "operator_cast" => {
                    let end = parameters_start(node).unwrap_or(node.end_byte());
                    path.push(self.tokens(node, end));
                    return Some((path, node));
                }
                "identifier" | "field_identifier" | "type_identifier" => {
                    path.push(self.tokens(node, node.end_byte()));
                    return Some((path, node));
                }
                _ => return None,
            }
        }
    }

    /// A class or scope name as path parts, without template arguments: `Rect<T>` → `["Rect"]`,
    /// `a::b::C<int>` → `["a", "b", "C"]`.
    fn scope_path(&self, node: Node) -> Vec<String> {
        match node.kind() {
            "template_type" => node
                .child_by_field_name("name")
                .map_or_else(Vec::new, |name| vec![self.tokens(name, name.end_byte())]),
            "qualified_identifier" | "nested_namespace_specifier" => {
                let mut path = Vec::new();
                let mut cursor = node.walk();
                for part in node.named_children(&mut cursor) {
                    if part.kind() != "comment" {
                        path.extend(self.scope_path(part));
                    }
                }
                path
            }
            _ => vec![self.tokens(node, node.end_byte())],
        }
    }

    /// The tokens of `node` that start before `end`, comments left out, spaced only between two words so neither
    /// formatting nor comments change a name: `operator /* eq */ ==` → `operator==`, `operator new []` →
    /// `operator new[]`, `operator const char *` → `operator const char*`.
    fn tokens(&self, node: Node, end: usize) -> String {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut text = String::new();
        let mut cursor = node.walk();
        loop {
            let token = cursor.node();
            let skipped = token.kind() == "comment" || token.start_byte() >= end;
            if !skipped && token.child_count() == 0 {
                let part = self.source[token.byte_range()].trim();
                if text.ends_with(is_word) && part.starts_with(is_word) {
                    text.push(' ');
                }
                text.push_str(part);
            }
            let entered = !skipped && cursor.goto_first_child();
            if !entered && !next_outside_subtree(&mut cursor, node) {
                return text;
            }
        }
    }
}

/// The declarator wrapped by one without a `declarator` field, skipping comments, calling conventions
/// (`void (__cdecl f)()`) and attributes.
fn inner_declarator(node: Node) -> Option<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).find(|child| {
        !matches!(
            child.kind(),
            "comment" | "ms_call_modifier" | "attribute_declaration" | "type_qualifier"
        )
    })
}

fn parameters_start(operator_cast: Node) -> Option<usize> {
    let mut node = operator_cast.child_by_field_name("declarator")?;
    loop {
        if node.kind() == "abstract_function_declarator" {
            return Some(node.start_byte());
        }
        node = node
            .child_by_field_name("declarator")
            .or_else(|| child_of_kind(node, "abstract_function_declarator"))?;
    }
}

fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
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
