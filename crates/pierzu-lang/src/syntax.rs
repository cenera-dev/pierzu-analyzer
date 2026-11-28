//! Small questions metrics ask about syntax nodes, so metrics never name a language's node kinds. Each answers
//! one language's grammar; the counting rules stay in the metric.

use tree_sitter::Node;

pub trait Syntax: Send + Sync {
    /// The node's insides belong to another unit or are not code Pierzu reads (a nested function, a macro's
    /// token tree), so a walk over a function skips them.
    fn is_opaque(&self, node: Node) -> bool;

    /// A branch or loop with a condition: `if` (each `else if` too), `while`, `for`, a C++ `do`, `?:`, `catch`, a
    /// `case` with a value. Not `else`, `default`, `loop` or a `match` itself.
    fn is_conditional(&self, node: Node) -> bool;

    /// Other paths the node opens: each arm of a multi-way branch beyond the first, an arm's guard, a
    /// `let ... else`. Rust: a `match` with n arms gives n - 1. Default: none (C++ counts each `case` as a
    /// conditional instead).
    fn extra_branches(&self, _node: Node) -> usize {
        0
    }

    /// The operator of a boolean sequence the node applies: `a && b`, `a || b` (C++ also `and` / `or`), a Rust
    /// `let` chain (`&&`).
    fn boolean_operator(&self, node: Node) -> Option<BooleanOperator>;

    /// How many `&&` / `||` operators the node itself applies. Default: one for a boolean operator.
    fn boolean_operators(&self, node: Node) -> usize {
        usize::from(self.boolean_operator(node).is_some())
    }

    /// The control-flow construct the node is, with its bodies; `None` for anything else.
    fn construct<'tree>(&self, node: Node<'tree>) -> Option<Construct<'tree>>;

    /// A jump to a label: Rust `break 'a` / `continue 'a`, C++ `goto`.
    fn is_labeled_jump(&self, node: Node) -> bool;

    /// Whether `node` calls `function` itself. `own_path` is the function's qualified unit name split at `::`
    /// (`["geo", "Rect", "area"]`). Rust: `f(..)` in a free function, `Self::f(..)` or `self.f(..)` in a method.
    /// C++: `f(..)`, `this->f(..)`, or a call whose written scope ends the function's own (`Rect::f(..)`).
    fn is_recursive_call(
        &self,
        function: Node,
        own_path: &[&str],
        node: Node,
        source: &str,
    ) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOperator {
    And,
    Or,
}

/// A control-flow construct and the nodes that are its bodies (what sits one level deeper inside it; not its
/// condition). Each metric decides which kinds it counts and which nest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Construct<'tree> {
    pub kind: ConstructKind,
    pub bodies: Vec<Node<'tree>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructKind {
    If,
    /// The `if` of an `else if`, a sibling of the `if` before it.
    ElseIf,
    /// A final `else` branch (not the `else` of `let ... else`).
    Else,
    /// `match`, `switch`.
    Switch,
    /// `for`, `while`, `loop`, `do`.
    Loop,
    /// Rust `let ... else`.
    LetElse,
    /// C++ `?:`.
    Ternary,
    Catch,
    /// Closures and lambdas.
    Closure,
}
