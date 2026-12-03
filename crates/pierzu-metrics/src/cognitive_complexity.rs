//! Cognitive complexity, after SonarSource's whitepaper: branches and loops cost more the deeper they are nested,
//! `else` / `else if` and labeled jumps cost 1, each run of the same boolean operator costs 1, and a function
//! that calls itself costs 1 more.

use crate::construct_walk::{FunctionTree, Visited, walk_nesting};
use crate::threshold;
use pierzu_core::{AnalyzedFile, Ctx, Finding, Metric, MetricConfig, Scope, Thresholds, Unit};
use pierzu_lang::{BooleanOperator, ConstructKind, Language, Syntax};
use tree_sitter::Node;

pub struct Cognitive;

const THRESHOLDS: Thresholds = Thresholds {
    warn: 15.0,
    error: 25.0,
};

impl Metric for Cognitive {
    fn id(&self) -> &'static str {
        "cognitive_complexity"
    }

    fn hint(&self) -> &'static str {
        "Return early for the special cases, and move nested loops and conditions into their own functions."
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::PerUnit
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
            ..MetricConfig::default()
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        threshold::per_function(self, ctx, "cognitive complexity", complexity)
    }
}

fn complexity(language: &dyn Language, file: &AnalyzedFile, unit: &Unit) -> usize {
    let syntax = language.syntax();
    let function = FunctionTree::of(file, unit);
    let source = file.parsed().source();
    let own_name = unit
        .name
        .split_once('#')
        .map_or(unit.name.as_str(), |(name, _)| name);
    let own_path: Vec<&str> = own_name.split("::").collect();
    let mut total = 0;
    let mut recursive = false;
    walk_nesting(syntax, &function, nests, |visited| {
        if let Some(construct) = &visited.construct {
            total += increment(construct.kind, visited.level);
        }
        total += usize::from(syntax.is_labeled_jump(visited.node));
        total += boolean_sequences(syntax, visited);
        recursive =
            recursive || syntax.is_recursive_call(function.node, &own_path, visited.node, source);
    });
    total + usize::from(recursive)
}

/// How a kind of construct scores: what it adds, and whether its bodies are one level deeper.
struct Rule {
    cost: Cost,
    nests: bool,
}

enum Cost {
    Free,
    One,
    OnePlusNesting,
}

fn rule(kind: ConstructKind) -> Rule {
    let (cost, nests) = match kind {
        ConstructKind::If
        | ConstructKind::Switch
        | ConstructKind::Loop
        | ConstructKind::LetElse
        | ConstructKind::Ternary
        | ConstructKind::Catch => (Cost::OnePlusNesting, true),
        ConstructKind::ElseIf | ConstructKind::Else => (Cost::One, true),
        ConstructKind::Closure => (Cost::Free, true),
        ConstructKind::Try | ConstructKind::MarkedBlock => (Cost::Free, false),
    };
    Rule { cost, nests }
}

fn increment(kind: ConstructKind, level: usize) -> usize {
    match rule(kind).cost {
        Cost::Free => 0,
        Cost::One => 1,
        Cost::OnePlusNesting => 1 + level,
    }
}

fn nests(kind: ConstructKind) -> bool {
    rule(kind).nests
}

enum Part<'tree> {
    Operand(Node<'tree>),
    Operator(BooleanOperator),
}

/// The sequences of the boolean expression starting at the visited node: its operators read in source order,
/// each switch between `&&` and `||` starting a new one (`a || b && c || d` has three). A parenthesized group is
/// an expression of its own.
fn boolean_sequences(syntax: &dyn Syntax, visited: &Visited) -> usize {
    if syntax.boolean_operator(visited.node).is_none()
        || syntax.boolean_operator(visited.parent).is_some()
    {
        return 0;
    }
    let mut sequences = 0;
    let mut previous = None;
    let mut stack = vec![Part::Operand(visited.node)];
    while let Some(part) = stack.pop() {
        match part {
            Part::Operator(operator) => {
                sequences += usize::from(previous != Some(operator));
                previous = Some(operator);
            }
            Part::Operand(node) => {
                if let Some(operator) = syntax.boolean_operator(node) {
                    push_operands(&mut stack, node, operator);
                }
            }
        }
    }
    sequences
}

/// Pushes the operands of `node` with `operator` between them, so they pop in source order.
fn push_operands<'tree>(
    stack: &mut Vec<Part<'tree>>,
    node: Node<'tree>,
    operator: BooleanOperator,
) {
    let mut cursor = node.walk();
    let operands: Vec<_> = node.named_children(&mut cursor).collect();
    for (index, operand) in operands.into_iter().enumerate().rev() {
        stack.push(Part::Operand(operand));
        if index > 0 {
            stack.push(Part::Operator(operator));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{function_values, source_values};
    use pierzu_lang::{Cpp, Rust};

    /// Negative fixtures give no finding, so the harness can't see an undercount there; check their values.
    #[test]
    fn functions_below_the_threshold_have_their_exact_values() {
        let cases: [(&str, &[(&str, usize)]); 5] = [
            (
                "negative/cognitive_complexity_below_warn.rs",
                &[("cognitive_complexity_below_warn::settle", 14)],
            ),
            (
                "negative/cognitive_complexity_below_warn.cpp",
                &[("settle", 14)],
            ),
            (
                "negative/cognitive_complexity_not_counted.rs",
                &[("cognitive_complexity_not_counted::load", 14)],
            ),
            (
                "negative/cognitive_complexity_not_counted.cpp",
                &[("load", 14)],
            ),
            (
                "negative/cognitive_complexity_nested_fn_separate.rs",
                &[
                    ("cognitive_complexity_nested_fn_separate::outer", 8),
                    ("cognitive_complexity_nested_fn_separate::outer::inner", 9),
                ],
            ),
        ];
        for (fixture, expected) in cases {
            let found = function_values("cognitive_complexity", fixture, complexity);
            let expected: Vec<_> = expected
                .iter()
                .map(|(unit, value)| (unit.to_string(), *value))
                .collect();
            assert_eq!(found, expected, "{fixture}");
        }
    }

    fn rust(source: &str) -> usize {
        source_values(&Rust, source, complexity)[0].1
    }

    fn cpp(source: &str) -> usize {
        source_values(&Cpp, source, complexity)[0].1
    }

    #[test]
    fn a_parenthesized_group_is_its_own_sequence() {
        assert_eq!(rust("fn f() -> bool { a && b && c }"), 1);
        assert_eq!(rust("fn f() -> bool { a && (b && c) }"), 2);
        assert_eq!(rust("fn f() -> bool { a || b && c }"), 2);
        assert_eq!(rust("fn f() -> bool { a || b && c || d }"), 3);
        assert_eq!(cpp("bool f() { return a && b || c && d || e; }"), 4);
        assert_eq!(cpp("bool f() { return a and b && c || d; }"), 2);
    }

    #[test]
    fn a_let_chain_is_one_sequence() {
        assert_eq!(rust("fn f() { if let Some(a) = x && b && c {} }"), 2);
    }

    #[test]
    fn nesting_inside_else_is_one_level_deeper() {
        assert_eq!(rust("fn f() { if a {} else { if b {} } }"), 4);
        assert_eq!(
            cpp("void f() { if (a) {} else if (b) { while (c) {} } }"),
            4
        );
    }

    #[test]
    fn recursion_counts_once_and_only_through_the_own_name() {
        assert_eq!(rust("fn f() { f(); f(); }"), 1);
        assert_eq!(rust("fn f<T>() { f::<T>(); }"), 1);
        let method = "impl T { fn f(&self) { Self::f(self); self.f(); Self::f::<u8>(self); } }";
        assert_eq!(rust(method), 1);
        assert_eq!(
            rust("impl T { fn f(&self) { f(); Other::f(); self.g(); } }"),
            0
        );
        assert_eq!(
            cpp("struct S { int f() { return this->f() + S::f() + f(); } };"),
            1
        );
        assert_eq!(cpp("template <class T> int f() { return f<T>(); }"), 1);
        assert_eq!(
            cpp("struct S { int f() { return this->template f<int>(); } };"),
            1
        );
        assert_eq!(cpp("void S::f() { S<int>::f(); }"), 1);
        assert_eq!(cpp("namespace geo { int f() { return geo::f(); } }"), 1);
        assert_eq!(
            cpp("namespace a { struct S { void f() { a::S::f(); } }; }"),
            1
        );
        assert_eq!(
            cpp("namespace a { struct S { void f() { b::S::f(); } }; }"),
            0
        );
        assert_eq!(cpp("struct S : B { void f() { B::f(); } };"), 0);
    }
}
