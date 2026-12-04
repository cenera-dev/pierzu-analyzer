//! The `SAFETY:` comment that says why a cast that bypasses the type system is sound: the C++ counterpart of the Rust
//! `// SAFETY:` comment above unsafe code.

use super::Cpp;
use super::const_overload::is_template_named;
use crate::Language;
use crate::safety_comments;
use crate::walk::starts_its_line;
use tree_sitter::Node;

/// A `reinterpret_cast`, `const_cast` or C-style cast with a `SAFETY:` comment on its own line directly above the
/// statement, declaration or member initializer that holds it, or above an expression between the two that starts its
/// own line. Only other comments may stand between, and no blank line. See [`place_in_loop_header`] for loops.
pub(super) fn has_safety_comment(cast: Node, source: &str) -> bool {
    if !bypasses_the_type_system(cast, source) {
        return false;
    }
    for node in std::iter::successors(Some(cast), Node::parent) {
        let kind = PlaceKind::of(node);
        if kind == PlaceKind::OtherCode {
            return false;
        }
        if starts_its_line(node, source) && safety_comment_above(node, source) {
            return true;
        }
        if kind == PlaceKind::Statement {
            return false;
        }
    }
    false
}

fn bypasses_the_type_system(cast: Node, source: &str) -> bool {
    match cast.kind() {
        "cast_expression" => true,
        "call_expression" => cast.child_by_field_name("function").is_some_and(|callee| {
            is_template_named(callee, "reinterpret_cast", source)
                || is_template_named(callee, "const_cast", source)
        }),
        _ => false,
    }
}

/// Where a cast stands, as the search for its comment goes up the tree.
#[derive(PartialEq)]
enum PlaceKind {
    /// An expression, what lists expressions, or the initializer of a `for`: the search goes on to the node that holds
    /// it.
    PartOfStatement,
    /// A statement, a declaration, a member initializer, or the condition or update of a `for` or `do`: the last place
    /// for the comment.
    Statement,
    /// The condition of an `if`, `switch` or `while`, the header of a range-based `for`, a block, a function, a type, a
    /// namespace, or code that does not parse: a comment above it explains more than the cast.
    OtherCode,
}

impl PlaceKind {
    fn of(node: Node) -> Self {
        if let Some(place) = place_in_loop_header(node) {
            return place;
        }
        match node.kind() {
            kind if kind.ends_with("_expression") => Self::PartOfStatement,
            "argument_list" | "initializer_list" | "initializer_pair" | "init_declarator" => {
                Self::PartOfStatement
            }
            "compound_statement" => Self::OtherCode,
            kind if kind.ends_with("_statement") => Self::Statement,
            "declaration" | "field_declaration" | "field_initializer" => Self::Statement,
            _ => Self::OtherCode,
        }
    }
}

/// A comment above a `for` explains its initializer, which runs once before the loop like the statement above it would;
/// a condition or update of a `for` or `do` runs on every turn and needs its own comment.
fn place_in_loop_header(node: Node) -> Option<PlaceKind> {
    let parent = node.parent()?;
    if !matches!(parent.kind(), "for_statement" | "do_statement") {
        return None;
    }
    let is_field = |field| parent.child_by_field_name(field) == Some(node);
    if is_field("initializer") {
        Some(PlaceKind::PartOfStatement)
    } else if is_field("condition") || is_field("update") {
        Some(PlaceKind::Statement)
    } else {
        None
    }
}

fn safety_comment_above(node: Node, source: &str) -> bool {
    let comments_above = std::iter::successors(node.prev_sibling(), |above| above.prev_sibling())
        .take_while(|above| Cpp.is_comment(*above));
    safety_comments::safety_comment_above(&Cpp, node, source, comments_above)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::descendants;
    use crate::{Cpp, parse_source};

    /// For each cast of `source` that bypasses the type system, in source order: whether a `SAFETY:` comment explains it.
    fn explained(source: &str) -> Vec<bool> {
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_owned()).unwrap();
        let source = file.source();
        descendants(file.tree().root_node())
            .filter(|node| bypasses_the_type_system(*node, source))
            .map(|cast| has_safety_comment(cast, source))
            .collect()
    }

    #[test]
    fn the_comment_above_the_statement_explains_the_cast() {
        let source =
            "int* f(const int* p) {\n    // SAFETY: owned.\n    return const_cast<int*>(p);\n}\n";
        assert_eq!(explained(source), [true]);
    }

    #[test]
    fn the_comment_above_a_for_explains_only_its_initializer() {
        let source = "void f(char* q) {
                          // SAFETY: q holds ints.
                          for (int* p = reinterpret_cast<int*>(q); p != (int*)q; p = (int*)q) {}
                          // SAFETY: q holds chars.
                          for (q = (char*)q; ; ) {}
                      }
";
        assert_eq!(explained(source), [true, false, false, true]);
    }

    #[test]
    fn the_comment_above_a_do_does_not_explain_its_condition() {
        let source = "void f(char* q) {
    // SAFETY: q holds ints.
    do {} while ((int*)q);
}
";
        assert_eq!(explained(source), [false]);
    }

    #[test]
    fn the_comment_above_an_if_or_a_range_for_does_not_explain_their_initializer() {
        let source = "void f(char* q) {
                          // SAFETY: q holds ints.
                          if (int* p = (int*)q; p) {}
                          // SAFETY: q holds ints.
                          for (int* p = (int*)q; int x : {*p}) {}
                      }
";
        assert_eq!(explained(source), [false, false]);
    }

    #[test]
    fn a_condition_or_update_on_its_own_line_takes_its_own_comment() {
        let source = "void f(char* q) {
                          for (int i = 0;
                               // SAFETY: q holds ints.
                               (int*)q;
                               // SAFETY: q holds ints.
                               q = (char*)(int*)q) {}
                      }
";
        assert_eq!(explained(source), [true, true, true]);
    }
}
