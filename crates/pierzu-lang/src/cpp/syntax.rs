use super::names::Names;
use crate::walk::has_parent_of_kind;
use crate::{BooleanOperator, Construct, ConstructKind, Placeholder, Syntax, TokenRole};
use tree_sitter::Node;

pub(super) struct CppSyntax;

impl Syntax for CppSyntax {
    fn is_opaque(&self, node: Node) -> bool {
        node.kind() == "function_definition"
    }

    fn is_conditional(&self, node: Node) -> bool {
        match node.kind() {
            "if_statement"
            | "for_statement"
            | "for_range_loop"
            | "while_statement"
            | "do_statement"
            | "conditional_expression"
            | "catch_clause" => true,
            "case_statement" => node.child_by_field_name("value").is_some(),
            _ => false,
        }
    }

    fn boolean_operator(&self, node: Node) -> Option<BooleanOperator> {
        if node.kind() != "binary_expression" {
            return None;
        }
        match node.child_by_field_name("operator")?.kind() {
            "&&" | "and" => Some(BooleanOperator::And),
            "||" | "or" => Some(BooleanOperator::Or),
            _ => None,
        }
    }

    fn construct<'tree>(&self, node: Node<'tree>) -> Option<Construct<'tree>> {
        let field = |name| node.child_by_field_name(name);
        let (kind, bodies) = match node.kind() {
            "if_statement" if has_parent_of_kind(node, "else_clause") => {
                (ConstructKind::ElseIf, vec![field("consequence")])
            }
            "if_statement" => (ConstructKind::If, vec![field("consequence")]),
            "else_clause" => (ConstructKind::Else, vec![Some(plain_else_body(node)?)]),
            "switch_statement" => (ConstructKind::Switch, vec![field("body")]),
            "for_statement" | "for_range_loop" | "while_statement" | "do_statement" => {
                (ConstructKind::Loop, vec![field("body")])
            }
            // GNU `a ?: b` has no consequence.
            "conditional_expression" => (
                ConstructKind::Ternary,
                vec![field("consequence"), field("alternative")],
            ),
            "catch_clause" => (ConstructKind::Catch, vec![field("body")]),
            "lambda_expression" => (ConstructKind::Closure, vec![field("body")]),
            _ => return None,
        };
        Some(Construct {
            kind,
            bodies: bodies.into_iter().flatten().collect(),
        })
    }

    fn is_labeled_jump(&self, node: Node) -> bool {
        node.kind() == "goto_statement"
    }

    fn is_recursive_call(
        &self,
        _function: Node,
        own_path: &[&str],
        node: Node,
        source: &str,
    ) -> bool {
        let Some((called, written_scope)) = node
            .child_by_field_name("function")
            .filter(|_| node.kind() == "call_expression")
            .and_then(call_target)
        else {
            return false;
        };
        let Some((own_name, own_scope)) = own_path.split_last() else {
            return false;
        };
        if *own_name != &source[called.byte_range()] {
            return false;
        }
        let names = Names::new(source);
        let written: Vec<String> = written_scope
            .into_iter()
            .flat_map(|scope| names.scope_path(scope))
            .collect();
        written.len() <= own_scope.len()
            && written
                .iter()
                .rev()
                .zip(own_scope.iter().rev())
                .all(|(written, own)| written == own)
    }

    /// Preprocessor lines are not compared (spec C3), but the code between `#if` and `#endif` is.
    fn token_role(&self, node: Node, parent: Option<Node>) -> Option<TokenRole> {
        let is_preprocessor_line = matches!(
            node.kind(),
            "preproc_include" | "preproc_def" | "preproc_function_def" | "preproc_call"
        ) || parent
            .is_some_and(|parent| is_preprocessor_line_part(node, parent));
        if is_preprocessor_line {
            return Some(TokenRole::Ignored);
        }
        let placeholder = match node.kind() {
            "identifier"
            | "field_identifier"
            | "type_identifier"
            | "namespace_identifier"
            | "statement_identifier" => Placeholder::Name,
            "number_literal" => Placeholder::Number,
            "string_literal" | "raw_string_literal" | "concatenated_string" => Placeholder::String,
            "char_literal" => Placeholder::Char,
            _ => return None,
        };
        Some(TokenRole::Normalized(placeholder))
    }
}

/// The directive of a conditional block (`#if A`, `#elif B`, `#else`, `#endif`, the line ends), not its code
/// (which can hold punctuation of the enclosing list, like an enumerator's `,`).
fn is_preprocessor_line_part(node: Node, parent: Node) -> bool {
    matches!(
        parent.kind(),
        "preproc_if" | "preproc_ifdef" | "preproc_elif" | "preproc_elifdef" | "preproc_else"
    ) && (node.kind().starts_with('#')
        || node.kind() == "\n"
        || ["condition", "name"]
            .into_iter()
            .any(|field| parent.child_by_field_name(field) == Some(node)))
}

/// The name called by `f(..)`, `f<T>(..)`, `this->f(..)` or `a::S::f(..)`, and the scopes written before it
/// (`a`, `S`).
fn call_target(callee: Node) -> Option<(Node, Vec<Node>)> {
    match callee.kind() {
        "identifier" | "template_function" => Some((untemplated(callee), Vec::new())),
        "field_expression" => {
            callee
                .child_by_field_name("argument")
                .filter(|object| object.kind() == "this")?;
            Some((
                untemplated(callee.child_by_field_name("field")?),
                Vec::new(),
            ))
        }
        "qualified_identifier" => {
            let mut scopes = Vec::new();
            let mut qualified = callee;
            loop {
                scopes.push(qualified.child_by_field_name("scope")?);
                let name = qualified.child_by_field_name("name")?;
                if name.kind() != "qualified_identifier" {
                    return Some((untemplated(name), scopes));
                }
                qualified = name;
            }
        }
        _ => None,
    }
}

/// `f<T>` and `template f<T>` → `f`.
fn untemplated(mut name: Node) -> Node {
    loop {
        let inner = match name.kind() {
            "template_function" | "template_method" => name.child_by_field_name("name"),
            "dependent_name" => name.named_child(0),
            _ => None,
        };
        match inner {
            Some(inner) => name = inner,
            None => return name,
        }
    }
}

/// The statement of an `else` that is not an `else if`.
fn plain_else_body(else_clause: Node) -> Option<Node> {
    let mut cursor = else_clause.walk();
    else_clause
        .named_children(&mut cursor)
        .find(|child| child.kind() != "comment")
        .filter(|body| body.kind() != "if_statement")
}
