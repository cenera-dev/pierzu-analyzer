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

    /// How many `&&` / `||` (C++ also `and` / `or`) operators the node itself applies.
    fn boolean_operators(&self, node: Node) -> usize;
}
