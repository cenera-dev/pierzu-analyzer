use super::constant_result;
use super::safety_comments;
use crate::walk::{child_of_kind, if_construct_kind, path_ending_in};
use crate::{BooleanOperator, Construct, ConstructKind, Placeholder, Syntax, TokenRole};
use tree_sitter::Node;

pub(super) struct RustSyntax;

impl Syntax for RustSyntax {
    fn has_safety_comment(&self, unsafe_code: Node, source: &str) -> bool {
        safety_comments::has_safety_comment(unsafe_code, source)
    }

    fn is_opaque(&self, node: Node) -> bool {
        matches!(node.kind(), "function_item" | "macro_invocation")
    }

    fn is_conditional(&self, node: Node) -> bool {
        match node.kind() {
            "if_expression" | "while_expression" | "for_expression" => true,
            "match_expression" => node.child_by_field_name("body").is_some_and(has_two_arms),
            "match_pattern" => node.child_by_field_name("condition").is_some(),
            "let_declaration" => node.child_by_field_name("alternative").is_some(),
            _ => false,
        }
    }

    fn is_closure(&self, node: Node) -> bool {
        node.kind() == "closure_expression"
    }

    fn condition<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        match node.kind() {
            "if_expression" | "while_expression" | "match_pattern" => {
                node.child_by_field_name("condition")
            }
            _ => None,
        }
    }

    fn boolean_operator(&self, node: Node) -> Option<BooleanOperator> {
        match node.kind() {
            "binary_expression" => match node.child_by_field_name("operator")?.kind() {
                "&&" => Some(BooleanOperator::And),
                "||" => Some(BooleanOperator::Or),
                _ => None,
            },
            "let_chain" => Some(BooleanOperator::And),
            _ => None,
        }
    }

    // `if let Some(a) = x && cond`: the `&&` of a let chain is a token of the chain, not an expression.
    fn boolean_operators(&self, node: Node) -> usize {
        if node.kind() != "let_chain" {
            return usize::from(self.boolean_operator(node).is_some());
        }
        let mut cursor = node.walk();
        node.children(&mut cursor)
            .filter(|child| child.kind() == "&&")
            .count()
    }

    fn construct<'tree>(&self, node: Node<'tree>) -> Option<Construct<'tree>> {
        let field = |name| node.child_by_field_name(name);
        let (kind, body) = match node.kind() {
            "if_expression" => (if_construct_kind(node), field("consequence")),
            "else_clause" => (ConstructKind::Else, Some(child_of_kind(node, "block")?)),
            "match_expression" => (ConstructKind::Switch, field("body")),
            "for_expression" | "while_expression" | "loop_expression" => {
                (ConstructKind::Loop, field("body"))
            }
            "let_declaration" => (ConstructKind::LetElse, Some(field("alternative")?)),
            "closure_expression" => (ConstructKind::Closure, field("body")),
            "unsafe_block" | "async_block" => {
                (ConstructKind::MarkedBlock, child_of_kind(node, "block"))
            }
            _ => return None,
        };
        Some(Construct {
            kind,
            bodies: body.into_iter().collect(),
        })
    }

    fn is_type_arguments(&self, node: Node) -> bool {
        node.kind() == "type_arguments"
    }

    fn is_labeled_jump(&self, node: Node) -> bool {
        matches!(node.kind(), "break_expression" | "continue_expression")
            && child_of_kind(node, "label").is_some()
    }

    fn called_name<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        let callee = node
            .child_by_field_name("function")
            .filter(|_| node.kind() == "call_expression")?;
        let callee = without_generic_arguments(callee);
        match callee.kind() {
            "identifier" => Some(callee),
            "scoped_identifier" => callee.child_by_field_name("name"),
            "field_expression" => callee.child_by_field_name("field"),
            _ => None,
        }
    }

    fn declares_local(&self, name: Node, source: &str) -> bool {
        let is_constant = || {
            let text = source.get(name.byte_range()).unwrap_or_default();
            text.starts_with(|c: char| c.is_uppercase())
        };
        matches!(name.kind(), "identifier" | "shorthand_field_identifier")
            && is_in_binding_pattern(name)
            && !is_constant()
    }

    fn declared_type_parameters<'tree>(&self, node: Node<'tree>) -> Vec<Node<'tree>> {
        let Some(parameters) = node.child_by_field_name("type_parameters") else {
            return Vec::new();
        };
        let mut cursor = parameters.walk();
        parameters
            .named_children(&mut cursor)
            .filter(|parameter| parameter.kind() == "type_parameter")
            .filter_map(|parameter| parameter.child_by_field_name("name"))
            .collect()
    }

    fn is_type_name(&self, name: Node) -> bool {
        let may_be_variant = || {
            let in_struct =
                path_ending_in(name, "scoped_type_identifier").and_then(|path| path.parent());
            in_struct.is_some_and(|parent| {
                matches!(parent.kind(), "struct_pattern" | "struct_expression")
            })
        };
        name.kind() == "type_identifier" && !may_be_variant()
    }

    fn may_use_type_parameter(&self, name: Node) -> bool {
        name.kind() == "identifier" && path_ending_in(name, "scoped_identifier").is_none()
    }

    fn is_recursive_call(
        &self,
        function: Node,
        own_path: &[&str],
        node: Node,
        source: &str,
    ) -> bool {
        let callee = node
            .child_by_field_name("function")
            .filter(|_| node.kind() == "call_expression");
        let (Some(own_name), Some(callee)) = (own_path.last(), callee) else {
            return false;
        };
        calls_own_name(
            without_generic_arguments(callee),
            function,
            own_name,
            source,
        )
    }

    fn token_role(&self, node: Node, parent: Option<Node>) -> Option<TokenRole> {
        if parent.is_some_and(|parent| is_macro_name(node, parent)) {
            return Some(TokenRole::Verbatim);
        }
        placeholder(node.kind()).map(TokenRole::Normalized)
    }

    /// `self: Box<Self>` is a `parameter` whose pattern is `self`, not a `self_parameter`.
    fn parameters<'tree>(&self, function: Node<'tree>, _source: &str) -> Vec<Node<'tree>> {
        let Some(list) = function.child_by_field_name("parameters") else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        list.named_children(&mut cursor)
            .filter(|parameter| {
                parameter.kind() == "parameter"
                    && parameter
                        .child_by_field_name("pattern")
                        .is_none_or(|pattern| pattern.kind() != "self")
            })
            .collect()
    }

    fn name_of_parameter_to_read<'source>(
        &self,
        parameter: Node,
        source: &'source str,
    ) -> Option<&'source str> {
        constant_result::name_of_parameter_to_read(parameter, source)
    }

    fn returns_only_a_constant(&self, function: Node, source: &str) -> bool {
        constant_result::returns_only_a_constant(function, source)
    }

    fn may_return_a_constant_on_purpose(&self, function: Node, source: &str) -> bool {
        constant_result::may_return_a_constant_on_purpose(function, source)
    }

    fn implements_an_interface(&self, function: Node, _source: &str) -> bool {
        constant_result::is_trait_method(function)
    }

    fn is_block(&self, node: Node) -> bool {
        node.kind() == "block"
    }
}

/// Inside the patterns that bind names, up to the parameter, `let`, `for`, closure, condition or match arm that holds
/// them: not the path of a tuple struct or struct pattern, a range bound or the guard of an arm.
fn is_in_binding_pattern(name: Node) -> bool {
    let mut child = name;
    while let Some(parent) = child.parent() {
        let is_field = |field: &str| parent.child_by_field_name(field) == Some(child);
        match parent.kind() {
            "parameter" | "let_declaration" | "for_expression" | "let_condition" => {
                return is_field("pattern");
            }
            "closure_parameters" => return true,
            "match_pattern" => return !is_field("condition"),
            "tuple_struct_pattern" | "struct_pattern" if is_field("type") => return false,
            "tuple_pattern"
            | "tuple_struct_pattern"
            | "struct_pattern"
            | "field_pattern"
            | "ref_pattern"
            | "mut_pattern"
            | "reference_pattern"
            | "slice_pattern"
            | "or_pattern"
            | "captured_pattern" => child = parent,
            _ => return false,
        }
    }
    false
}

fn has_two_arms(match_block: Node) -> bool {
    let mut cursor = match_block.walk();
    match_block
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "match_arm")
        .nth(1)
        .is_some()
}

fn without_generic_arguments(callee: Node) -> Node {
    if callee.kind() == "generic_function" {
        callee.child_by_field_name("function").unwrap_or(callee)
    } else {
        callee
    }
}

/// Whether `callee` names `own_name` in a way that can call `function` itself: a plain name (outside a method),
/// `Self::name` or `self.name`.
fn calls_own_name(callee: Node, function: Node, own_name: &str, source: &str) -> bool {
    let is_own_name = |node: Node| &source[node.byte_range()] == own_name;
    let field = |name| callee.child_by_field_name(name);
    match callee.kind() {
        // In a method, a plain `f()` calls a free function, never the method itself.
        "identifier" => is_own_name(callee) && !is_method(function),
        "scoped_identifier" => {
            field("path").is_some_and(|path| &source[path.byte_range()] == "Self")
                && field("name").is_some_and(is_own_name)
        }
        "field_expression" => {
            field("value").is_some_and(|value| value.kind() == "self")
                && field("field").is_some_and(is_own_name)
        }
        _ => false,
    }
}

fn is_macro_name(node: Node, parent: Node) -> bool {
    match parent.kind() {
        "macro_invocation" => parent.child_by_field_name("macro") == Some(node),
        // A call inside another macro's arguments is not parsed: just a name and a `!`.
        "token_tree" => {
            node.kind() == "identifier"
                && node.next_sibling().is_some_and(|next| next.kind() == "!")
        }
        _ => false,
    }
}

fn placeholder(kind: &str) -> Option<Placeholder> {
    Some(match kind {
        "identifier"
        | "field_identifier"
        | "type_identifier"
        | "shorthand_field_identifier"
        | "metavariable" => Placeholder::Name,
        "lifetime" | "label" => Placeholder::Lifetime,
        "string_literal" | "raw_string_literal" => Placeholder::String,
        "char_literal" => Placeholder::Char,
        "integer_literal" => Placeholder::Integer,
        "float_literal" => Placeholder::Float,
        _ => return None,
    })
}

fn is_method(function: Node) -> bool {
    owner_item(function).is_some_and(|owner| matches!(owner.kind(), "impl_item" | "trait_item"))
}

/// The item whose body holds `function`: an `impl`, a `trait`, a `mod`, or none for a top-level function.
pub(super) fn owner_item(function: Node) -> Option<Node> {
    function.parent().and_then(|items| items.parent())
}
