use crate::walk::{child_of_kind, has_parent_of_kind};
use crate::{BooleanOperator, Construct, ConstructKind, Placeholder, Syntax, TokenRole};
use tree_sitter::Node;

pub(super) struct RustSyntax;

impl Syntax for RustSyntax {
    fn is_opaque(&self, node: Node) -> bool {
        matches!(node.kind(), "function_item" | "macro_invocation")
    }

    fn is_conditional(&self, node: Node) -> bool {
        matches!(
            node.kind(),
            "if_expression" | "while_expression" | "for_expression"
        )
    }

    fn extra_branches(&self, node: Node) -> usize {
        match node.kind() {
            "match_block" => {
                let mut cursor = node.walk();
                node.named_children(&mut cursor)
                    .filter(|child| child.kind() == "match_arm")
                    .count()
                    .saturating_sub(1)
            }
            "match_pattern" => usize::from(node.child_by_field_name("condition").is_some()),
            "let_declaration" => usize::from(node.child_by_field_name("alternative").is_some()),
            _ => 0,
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
            "if_expression" if has_parent_of_kind(node, "else_clause") => {
                (ConstructKind::ElseIf, field("consequence"))
            }
            "if_expression" => (ConstructKind::If, field("consequence")),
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

    fn is_recursive_call(
        &self,
        function: Node,
        own_path: &[&str],
        node: Node,
        source: &str,
    ) -> bool {
        let text = |node: Node| &source[node.byte_range()];
        let Some(mut callee) = node
            .child_by_field_name("function")
            .filter(|_| node.kind() == "call_expression")
        else {
            return false;
        };
        if callee.kind() == "generic_function"
            && let Some(inner) = callee.child_by_field_name("function")
        {
            callee = inner;
        }
        let field = |name| callee.child_by_field_name(name);
        let called = match callee.kind() {
            // In a method, a plain `f()` calls a free function, never the method itself.
            "identifier" if own_path.last() == Some(&text(callee)) && !is_method(function) => {
                Some(callee)
            }
            "scoped_identifier" if field("path").is_some_and(|path| text(path) == "Self") => {
                field("name")
            }
            "field_expression" if field("value").is_some_and(|value| value.kind() == "self") => {
                field("field")
            }
            _ => None,
        };
        called.is_some_and(|called| own_path.last() == Some(&text(called)))
    }

    fn token_role(&self, node: Node, parent: Option<Node>) -> Option<TokenRole> {
        let is_macro_name = parent.is_some_and(|parent| match parent.kind() {
            "macro_invocation" => parent.child_by_field_name("macro") == Some(node),
            // A call inside another macro's arguments is not parsed: just a name and a `!`.
            "token_tree" => {
                node.kind() == "identifier"
                    && node.next_sibling().is_some_and(|next| next.kind() == "!")
            }
            _ => false,
        });
        if is_macro_name {
            return Some(TokenRole::Verbatim);
        }
        let placeholder = match node.kind() {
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
        };
        Some(TokenRole::Normalized(placeholder))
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

    fn is_block(&self, node: Node) -> bool {
        node.kind() == "block"
    }
}

fn is_method(function: Node) -> bool {
    function
        .parent()
        .and_then(|items| items.parent())
        .is_some_and(|owner| matches!(owner.kind(), "impl_item" | "trait_item"))
}
