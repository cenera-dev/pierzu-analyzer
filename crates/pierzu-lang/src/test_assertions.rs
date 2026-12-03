//! Tests that check nothing, as each language finds them.

use pierzu_core::Assertion;
use std::collections::HashSet;
use std::ops::{Range, RangeInclusive};
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestWithoutAssertion {
    /// What tells the test apart from others in the file: its name, or its test macro call.
    pub name: String,
    /// From its first attribute or its test macro call to its end, 1-based. A finding points at the first line, so a
    /// suppression above the test applies.
    pub lines: RangeInclusive<usize>,
}

impl TestWithoutAssertion {
    /// A test from `first` (its first attribute or its macro call) to the end of `last` (its body).
    pub(crate) fn at(name: String, first: Node, last: Node) -> Self {
        Self {
            name,
            lines: first.start_position().row + 1..=last.end_position().row + 1,
        }
    }
}

/// The names that assert in one language, with those the project adds.
pub(crate) struct AssertionNames<'a> {
    pub prefixes: &'static [&'static str],
    pub names: &'static [&'static str],
    /// Matched as prefixes.
    pub added: &'a [String],
}

impl AssertionNames<'_> {
    pub fn asserts(&self, name: &str) -> bool {
        self.names.contains(&name)
            || names_a_check(name)
            || self.prefixes.iter().any(|prefix| name.starts_with(prefix))
            || self
                .added
                .iter()
                .any(|prefix| name.starts_with(prefix.as_str()))
    }
}

/// The first words of the name of a function that checks, wherever it is defined: `expect_sum`, `CheckSum`.
const CHECKING_WORDS: &[&str] = &[
    "assert", "check", "expect", "verify", "Assert", "Check", "Expect", "Verify",
];

/// Whether the name starts with a word that says the function checks: `expect_sum` and `ExpectSum` do,
/// `expected_sum` and `checkout` do not.
fn names_a_check(name: &str) -> bool {
    CHECKING_WORDS.iter().any(|word| {
        name.strip_prefix(word).is_some_and(|rest| {
            rest.is_empty() || rest.starts_with(|c: char| c == '_' || c.is_ascii_uppercase())
        })
    })
}

/// A function or a macro of the file that a test can call to assert.
pub(crate) struct Helper<'a> {
    pub name: &'a str,
    /// Its own code has an assertion.
    pub asserts: bool,
    /// The names its code calls.
    pub calls: Vec<&'a str>,
}

/// The names of the helpers that assert, in their own code or through other helpers of the file, at any depth.
pub(crate) fn asserting_helpers<'a>(helpers: &[Helper<'a>]) -> HashSet<&'a str> {
    let mut asserting: HashSet<&str> = helpers
        .iter()
        .filter(|helper| helper.asserts)
        .map(|helper| helper.name)
        .collect();
    loop {
        let known = asserting.len();
        for helper in helpers {
            if !asserting.contains(helper.name)
                && helper.calls.iter().any(|name| asserting.contains(name))
            {
                asserting.insert(helper.name);
            }
        }
        if asserting.len() == known {
            return asserting;
        }
    }
}

/// What a language reads as a literal, and as a literal that only names an assertion (`assert(ok && "why")`).
pub(crate) struct LiteralKinds {
    pub is_literal: fn(Node) -> bool,
    pub is_message: fn(Node) -> bool,
}

impl LiteralKinds {
    /// The bytes of the literals of the first `checked` arguments of a list in brackets (`(total, 42, "message")`), in
    /// source order and with their minus sign.
    pub fn in_arguments(&self, arguments: Node, checked: usize) -> Vec<Range<usize>> {
        let mut cursor = arguments.walk();
        let children: Vec<Node> = arguments.children(&mut cursor).collect();
        let checked = children.split(|child| child.kind() == ",").take(checked);
        let nodes = checked.flatten();
        nodes.flat_map(|node| self.inside(*node)).collect()
    }

    /// In source order. A literal is not entered: its text is one value. A loop, not a recursion, so that nested code as
    /// deep as the safety limit allows fits on the stack.
    fn inside(&self, node: Node) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut stack = vec![node];
        while let Some(node) = stack.pop() {
            if !(self.is_literal)(node) {
                let mut cursor = node.walk();
                let children: Vec<Node> = node.children(&mut cursor).collect();
                stack.extend(children.into_iter().rev());
            } else if !(self.is_message)(node) {
                found.push(with_sign(node));
            }
        }
        found
    }
}

/// A `-` before the literal is its sign when nothing that it could subtract from comes before it: `, -1`, `== -1`.
fn with_sign(literal: Node) -> Range<usize> {
    let minus = literal
        .prev_sibling()
        .filter(|previous| previous.kind() == "-");
    let sign = minus.filter(|minus| minus.prev_sibling().is_none_or(|node| !node.is_named()));
    sign.unwrap_or(literal).start_byte()..literal.end_byte()
}

/// Where an assertion is: the node that names it, and its bytes with its arguments.
pub(crate) type Place<'tree> = (Node<'tree>, Range<usize>);

/// The assertion at `place`, whose checked literals are at `literals`, in source order and inside it.
pub(crate) fn assertion(
    (node, bytes): &Place,
    literals: &[Range<usize>],
    source: &str,
) -> Assertion {
    let text = |range: Range<usize>| source.get(range).unwrap_or_default();
    let mut without_literals = String::new();
    let mut from = bytes.start;
    for literal in literals {
        without_literals.push_str(text(from..literal.start));
        without_literals.push_str(" _ ");
        from = literal.end;
    }
    without_literals.push_str(text(from..bytes.end));
    let words = without_literals.split_whitespace();
    Assertion {
        line: node.start_position().row + 1,
        literals: literals
            .iter()
            .map(|literal| text(literal.clone()).replace("\r\n", "\n"))
            .collect(),
        without_literals: words.collect::<Vec<_>>().join(" "),
    }
}

/// Those that are not inside an earlier one: an assertion inside another (`assert_eq!(f().unwrap(), 1)`) is a part of
/// it. `places` are in source order.
pub(crate) fn outermost<'tree>(
    places: impl Iterator<Item = Place<'tree>>,
) -> impl Iterator<Item = Place<'tree>> {
    let mut end = 0;
    places.filter(move |(_, bytes)| {
        let is_outside = bytes.start >= end;
        if is_outside {
            end = bytes.end;
        }
        is_outside
    })
}

/// A body that holds only comments, if any.
pub(crate) fn is_empty(body: Node, is_comment: impl Fn(Node) -> bool) -> bool {
    let mut cursor = body.walk();
    body.named_children(&mut cursor).all(is_comment)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_assert_through_a_chain_in_any_order() {
        let helper = |name, asserts, calls: &[&'static str]| Helper {
            name,
            asserts,
            calls: calls.to_vec(),
        };
        let helpers = [
            helper("outer", false, &["middle"]),
            helper("middle", false, &["inner", "print"]),
            helper("inner", true, &[]),
            helper("print", false, &["format"]),
        ];
        let mut asserting: Vec<&str> = asserting_helpers(&helpers).into_iter().collect();
        asserting.sort_unstable();
        assert_eq!(asserting, ["inner", "middle", "outer"]);
    }

    #[test]
    fn a_check_is_named_by_its_first_word() {
        for name in [
            "expect_sum",
            "ExpectSum",
            "check",
            "verify_all",
            "assertSorted",
        ] {
            assert!(names_a_check(name), "{name}");
        }
        for name in [
            "expected_sum",
            "Expected",
            "checkout",
            "run_check",
            "Verifying",
        ] {
            assert!(!names_a_check(name), "{name}");
        }
    }
}
