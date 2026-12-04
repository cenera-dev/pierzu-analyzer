//! A tree walk that knows the names enclosing each node (modules, namespaces, types, functions), shared by the
//! languages' unit extraction.

use crate::ConstructKind;
use tree_sitter::{Node, TreeCursor};

pub(crate) struct Visit<'tree> {
    /// Names added for everything inside the node, outermost first.
    pub scope: Vec<String>,
    /// The node whose children are walked next; `None` skips everything inside.
    pub inside: Option<Node<'tree>>,
}

impl<'tree> Visit<'tree> {
    pub fn descend(node: Node<'tree>) -> Self {
        Self::enter(Vec::new(), node)
    }

    pub fn enter(scope: Vec<String>, inside: Node<'tree>) -> Self {
        Self {
            scope,
            inside: Some(inside),
        }
    }

    pub fn skip() -> Self {
        Self {
            scope: Vec::new(),
            inside: None,
        }
    }
}

enum Step<'tree> {
    Visit(Node<'tree>),
    Leave(usize),
}

/// Visits the named nodes below `root` in source order, telling `visit` the names around each one. It keeps its
/// own stack instead of recursing, so a deeply nested file (a long `else if` chain, a huge expression) can't
/// overflow the thread's stack.
pub(crate) fn walk_scopes<'tree>(
    root: Node<'tree>,
    mut scope: Vec<String>,
    mut visit: impl FnMut(Node<'tree>, &[String]) -> Visit<'tree>,
) {
    let mut stack = Vec::new();
    push_children(&mut stack, root);
    while let Some(step) = stack.pop() {
        match step {
            Step::Leave(count) => scope.truncate(scope.len() - count),
            Step::Visit(node) => {
                let Visit {
                    scope: added,
                    inside,
                } = visit(node, &scope);
                let Some(inside) = inside else {
                    continue;
                };
                if !added.is_empty() {
                    stack.push(Step::Leave(added.len()));
                    scope.extend(added);
                }
                push_children(&mut stack, inside);
            }
        }
    }
}

fn push_children<'tree>(stack: &mut Vec<Step<'tree>>, node: Node<'tree>) {
    let start = stack.len();
    let mut cursor = node.walk();
    stack.extend(node.named_children(&mut cursor).map(Step::Visit));
    stack[start..].reverse();
}

/// Every node below `root`, named or not, in source order; iterative like [`walk_scopes`].
pub(crate) fn descendants<'tree>(root: Node<'tree>) -> impl Iterator<Item = Node<'tree>> {
    descendants_outside(root, |_| false)
}

/// The same, without what is inside the nodes that `closed` accepts (a nested function, say); those nodes are visited.
pub(crate) fn descendants_outside<'tree>(
    root: Node<'tree>,
    closed: impl Fn(Node) -> bool,
) -> impl Iterator<Item = Node<'tree>> {
    let mut cursor = root.walk();
    let mut more = cursor.goto_first_child();
    std::iter::from_fn(move || {
        if !more {
            return None;
        }
        let node = cursor.node();
        more =
            (!closed(node) && cursor.goto_first_child()) || next_outside_subtree(&mut cursor, root);
        Some(node)
    })
}

/// Whether `text` is `expected` once its whitespace is removed (`# pragma` is `#pragma`).
pub(crate) fn eq_ignoring_whitespace(text: &str, expected: &str) -> bool {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .eq(expected.chars())
}

/// The 0-based last row holding a character of `node`; a Rust comment's range can end after its newline.
pub(crate) fn last_row(node: Node) -> usize {
    let (start, end) = (node.start_position(), node.end_position());
    if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    }
}

/// Whether only whitespace comes before `node` on its first line.
pub(crate) fn starts_its_line(node: Node, source: &str) -> bool {
    let before = &source[..node.start_byte()];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    before[line_start..].trim().is_empty()
}

/// Moves `cursor` past the current node's subtree to the next node inside `root`; `false` when there is none.
pub fn next_outside_subtree(cursor: &mut TreeCursor, root: Node) -> bool {
    loop {
        if cursor.node() == root {
            return false;
        }
        if cursor.goto_next_sibling() {
            return true;
        }
        if !cursor.goto_parent() {
            return false;
        }
    }
}

/// `name` under `scope`, joined with `::`; just `name` when nothing encloses it.
pub(crate) fn qualified(scope: &[String], name: &str) -> String {
    if scope.is_empty() {
        name.to_string()
    } else {
        format!("{}::{name}", scope.join("::"))
    }
}

/// Source text with runs of whitespace collapsed to one space, so a name never spans lines.
pub(crate) fn collapsed_text(source: &str, node: Node) -> String {
    source[node.byte_range()]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The path of `kind` that `name` ends, as its `name` field: `Either::L` for `L`.
pub(crate) fn path_ending_in<'tree>(name: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let path = name.parent().filter(|path| path.kind() == kind)?;
    (path.child_by_field_name("name") == Some(name)).then_some(path)
}

pub(crate) fn child_of_kind<'tree>(node: Node<'tree>, kind: &str) -> Option<Node<'tree>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
}

/// The one named child of `node` that is not a comment; `None` when there are none or several.
pub(crate) fn only_named_code_child<'tree>(
    node: Node<'tree>,
    is_comment: impl Fn(Node) -> bool,
) -> Option<Node<'tree>> {
    let mut cursor = node.walk();
    let mut code = node
        .named_children(&mut cursor)
        .filter(|child| !is_comment(*child));
    match (code.next(), code.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

pub(crate) fn has_named_code_child(node: Node, is_comment: impl Fn(Node) -> bool) -> bool {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .any(|child| !is_comment(child))
}

pub(crate) fn has_parent_of_kind(node: Node, kind: &str) -> bool {
    node.parent().is_some_and(|parent| parent.kind() == kind)
}

/// An `if` written right after `else` is an `else if`. Both grammars name the `else` part `else_clause`.
pub(crate) fn if_construct_kind(if_node: Node) -> ConstructKind {
    if has_parent_of_kind(if_node, "else_clause") {
        ConstructKind::ElseIf
    } else {
        ConstructKind::If
    }
}
