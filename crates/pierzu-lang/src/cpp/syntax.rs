use super::accepted_forms::has_unread_callee;
use super::const_overload::removes_const_from_const_overload;
use super::constant_result;
use super::names::{Names, parameter_list};
use super::safety_comments;
use super::units::outermost_template;
use crate::walk::{
    child_of_kind, descendants, has_parent_of_kind, if_construct_kind, next_outside_subtree,
    path_ending_in,
};
use crate::{
    BooleanOperator, ConstDeclaration, Construct, ConstructKind, Placeholder, Syntax, TokenRole,
};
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
            "switch_statement" => has_valued_case(node),
            _ => false,
        }
    }

    fn is_closure(&self, node: Node) -> bool {
        node.kind() == "lambda_expression"
    }

    /// The condition of an `if` or a `while` is the value of its `condition_clause`, which also holds the
    /// init-statement.
    fn condition<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        match node.kind() {
            "for_statement" | "do_statement" | "conditional_expression" => {
                node.child_by_field_name("condition")
            }
            "condition_clause" => node
                .parent()
                .filter(|branch| matches!(branch.kind(), "if_statement" | "while_statement"))
                .and_then(|_| node.child_by_field_name("value")),
            _ => None,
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
            "if_statement" => (if_construct_kind(node), vec![field("consequence")]),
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
            "try_statement" => (try_construct_kind(node)?, vec![field("body")]),
            "catch_clause" => (ConstructKind::Catch, vec![field("body")]),
            "lambda_expression" => (ConstructKind::Closure, vec![field("body")]),
            _ => return None,
        };
        Some(Construct {
            kind,
            bodies: bodies.into_iter().flatten().collect(),
        })
    }

    fn is_type_arguments(&self, node: Node) -> bool {
        node.kind() == "template_argument_list"
    }

    fn is_labeled_jump(&self, node: Node) -> bool {
        node.kind() == "goto_statement"
    }

    fn called_name<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>> {
        let mut callee = node
            .child_by_field_name("function")
            .filter(|_| node.kind() == "call_expression")?;
        loop {
            callee = match callee.kind() {
                "identifier" | "field_identifier" => return Some(callee),
                "qualified_identifier" | "template_function" | "template_method" => {
                    callee.child_by_field_name("name")?
                }
                "field_expression" => callee.child_by_field_name("field")?,
                "dependent_name" => callee.named_child(0)?,
                _ => return None,
            };
        }
    }

    fn declares_local(&self, name: Node, _source: &str) -> bool {
        name.kind() == "identifier" && is_declared_name(name)
    }

    fn declared_type_parameters<'tree>(&self, node: Node<'tree>) -> Vec<Node<'tree>> {
        if node.kind() != "template_declaration" {
            return Vec::new();
        }
        let Some(parameters) = node.child_by_field_name("parameters") else {
            return Vec::new();
        };
        let mut cursor = parameters.walk();
        parameters
            .named_children(&mut cursor)
            .filter_map(|parameter| match parameter.kind() {
                "type_parameter_declaration" | "variadic_type_parameter_declaration" => {
                    child_of_kind(parameter, "type_identifier")
                }
                "optional_type_parameter_declaration" => parameter.child_by_field_name("name"),
                _ => None,
            })
            .collect()
    }

    fn is_type_name(&self, name: Node) -> bool {
        name.kind() == "type_identifier"
    }

    fn may_use_type_parameter(&self, name: Node) -> bool {
        matches!(name.kind(), "identifier" | "namespace_identifier")
            && path_ending_in(name, "qualified_identifier").is_none()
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
            .filter(|_| node.kind() == "call_expression" && !has_unread_callee(node))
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

    /// Preprocessor lines are not compared, but the code between `#if` and `#endif` is.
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

    /// Plain and defaulted parameter declarations and a C-style `...`; parameter packs (`Ts... rest`) are not
    /// counted.
    fn parameters<'tree>(&self, function: Node<'tree>, source: &str) -> Vec<Node<'tree>> {
        let Some(list) = parameter_list(function, source) else {
            return Vec::new();
        };
        let mut cursor = list.walk();
        let parameters: Vec<_> = list
            .children(&mut cursor)
            .filter(|child| {
                matches!(
                    child.kind(),
                    "parameter_declaration" | "optional_parameter_declaration" | "..."
                )
            })
            .collect();
        if let [only] = parameters[..]
            && is_void(only, source)
        {
            return Vec::new();
        }
        parameters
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

    fn implements_an_interface(&self, function: Node, source: &str) -> bool {
        constant_result::implements_an_interface(function, source)
    }

    fn is_defined_with_its_scope(&self, function: Node, source: &str) -> bool {
        constant_result::is_defined_with_its_scope(function, source)
    }

    fn is_block(&self, node: Node) -> bool {
        node.kind() == "compound_statement"
    }

    fn removes_const_from_const_overload(&self, cast: Node, source: &str) -> bool {
        removes_const_from_const_overload(cast, source)
    }

    fn has_safety_comment(&self, unsafe_code: Node, source: &str) -> bool {
        safety_comments::has_safety_comment(unsafe_code, source)
    }

    fn const_declaration(&self, function: Node, source: &str) -> Option<ConstDeclaration> {
        let body = function.child_by_field_name("body")?;
        let mut declaration = ConstDeclaration {
            written: String::new(),
            without_const: String::new(),
        };
        let tokens = descendants(outermost_template(function))
            .take_while(|node| node.start_byte() < body.start_byte())
            .filter(|node| node.child_count() == 0 && node.kind() != "comment");
        for token in tokens {
            let text = &source[token.byte_range()];
            push_token(&mut declaration.written, text);
            if token.kind() != "const" {
                push_token(&mut declaration.without_const, text);
            }
        }
        Some(declaration)
    }
}

/// The name in the declarator of a parameter, a variable or a structured binding: not an array size, an initial value,
/// a field or a function that a block declares.
fn is_declared_name(name: Node) -> bool {
    let mut child = name;
    while let Some(parent) = child.parent() {
        let is_declarator = || {
            let mut cursor = parent.walk();
            let mut declarators = parent.children_by_field_name("declarator", &mut cursor);
            declarators.any(|declarator| declarator == child)
        };
        match parent.kind() {
            "parameter_declaration"
            | "optional_parameter_declaration"
            | "declaration"
            | "for_range_loop" => return is_declarator(),
            "reference_declarator"
            | "parenthesized_declarator"
            | "structured_binding_declarator" => {}
            "function_declarator" if child.kind() == "parenthesized_declarator" => {}
            "pointer_declarator" | "array_declarator" | "init_declarator" if is_declarator() => {}
            _ => return false,
        }
        child = parent;
    }
    false
}

/// A `case` with a value belongs to the nearest `switch` around it, wherever it sits in that switch's body.
fn has_valued_case(switch: Node) -> bool {
    let Some(body) = switch.child_by_field_name("body") else {
        return false;
    };
    let mut cursor = body.walk();
    let mut more = cursor.goto_first_child();
    while more {
        let node = cursor.node();
        if node.kind() == "case_statement" && node.child_by_field_name("value").is_some() {
            return true;
        }
        let enters = node.kind() != "switch_statement" && cursor.goto_first_child();
        more = enters || next_outside_subtree(&mut cursor, body);
    }
    false
}

fn push_token(text: &mut String, token: &str) {
    if !text.is_empty() {
        text.push(' ');
    }
    text.push_str(token);
}

/// `(void)`: one unnamed parameter of type `void`.
fn is_void(parameter: Node, source: &str) -> bool {
    parameter.kind() == "parameter_declaration"
        && parameter.child_by_field_name("declarator").is_none()
        && parameter
            .child_by_field_name("type")
            .is_some_and(|kind| source.get(kind.byte_range()) == Some("void"))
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

/// A `try` block, unless it is a function-try-block (`void f() try { }`): that is the function's body, which is
/// not a construct.
fn try_construct_kind(try_statement: Node) -> Option<ConstructKind> {
    (!has_parent_of_kind(try_statement, "function_definition")).then_some(ConstructKind::Try)
}

#[cfg(test)]
mod tests {
    use crate::{Cpp, Language, parse_source};

    /// The parameter count of each function unit of `source`.
    fn counts(source: &str) -> Vec<usize> {
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_string()).unwrap();
        let root = file.tree().root_node();
        Cpp.function_units(&file)
            .iter()
            .map(|unit| {
                let function = root
                    .descendant_for_byte_range(unit.node_bytes.start, unit.node_bytes.end)
                    .unwrap();
                Cpp.syntax().parameters(function, file.source()).len()
            })
            .collect()
    }

    #[test]
    fn parameters_are_found_through_the_declarators_around_the_name() {
        let source = "int* p(int a) { return 0; }\n\
                      int& r(int a, int b) { return a; }\n\
                      int (*fp(int a, int b, int c))(double) { return 0; }\n\
                      void (__cdecl cc)(int a) {}\n\
                      struct S { operator int() const { return 0; } };\n\
                      int (S::*pm(int a, int b))() { return 0; }\n\
                      template <> int t<int>(int a) { return a; }\n";
        assert_eq!(counts(source), [1, 2, 3, 1, 0, 2, 1]);
    }

    #[test]
    fn void_means_no_parameters_but_a_void_pointer_is_one() {
        assert_eq!(counts("int f(void) {}\nint g(void*) {}\n"), [0, 1]);
    }
}
