//! A walk over a function that knows how deeply each node is nested in control-flow constructs.

use pierzu_lang::{Construct, ConstructKind, Syntax};
use tree_sitter::Node;

pub(crate) struct Visited<'tree> {
    pub node: Node<'tree>,
    pub parent: Node<'tree>,
    /// How many construct bodies enclose the node, counting only constructs the walk's `nests` accepts.
    pub level: usize,
    pub construct: Option<Construct<'tree>>,
}

/// Visits the named nodes inside `function` in source order, opaque subtrees left out. The bodies of a
/// construct whose kind `nests` accepts are one level deeper than the construct. Keeps its own stack, so deeply
/// nested code can't overflow the thread's stack.
pub(crate) fn walk_nesting<'tree>(
    syntax: &dyn Syntax,
    function: Node<'tree>,
    nests: fn(ConstructKind) -> bool,
    mut visit: impl FnMut(&Visited<'tree>),
) {
    let mut stack = Vec::new();
    push_children(&mut stack, function, 0, &[]);
    while let Some((node, parent, level)) = stack.pop() {
        if syntax.is_opaque(node) {
            continue;
        }
        let visited = Visited {
            node,
            parent,
            level,
            construct: syntax.construct(node),
        };
        visit(&visited);
        let bodies = match &visited.construct {
            Some(construct) if nests(construct.kind) => construct.bodies.as_slice(),
            _ => &[],
        };
        push_children(&mut stack, node, level, bodies);
    }
}

fn push_children<'tree>(
    stack: &mut Vec<(Node<'tree>, Node<'tree>, usize)>,
    node: Node<'tree>,
    level: usize,
    bodies: &[Node<'tree>],
) {
    let start = stack.len();
    let mut cursor = node.walk();
    stack.extend(
        node.named_children(&mut cursor)
            .map(|child| (child, node, level + usize::from(bodies.contains(&child)))),
    );
    stack[start..].reverse();
}
