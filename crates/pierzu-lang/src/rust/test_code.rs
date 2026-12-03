//! Which parts of a Rust file are test code.

use super::attributes::{
    attribute_items_above, attribute_of, is_test_attribute, path_and_arguments,
};
use crate::paths::normal_parts;
use crate::walk::eq_ignoring_whitespace;
use pierzu_core::ParsedFile;
use std::ops::Range;
use tree_sitter::Node;

const TEST_DIRECTORIES: &[&str] = &["tests", "benches", "examples"];

/// The whole file when it is a test file (see [`is_test_file`]); otherwise every item under `#[cfg(test)]` or
/// starting with `#![cfg(test)]`, and every function with a test attribute (`#[test]`, `#[tokio::test]`, any
/// attribute whose path ends in `test`, and `#[rstest]`), from its first attribute to its end.
pub(super) fn test_ranges(file: &ParsedFile) -> Vec<Range<usize>> {
    let source = file.source();
    let root = file.tree().root_node();
    if is_test_file(file) || has_inner_cfg_test(root, source) {
        let whole_file = 0..source.len();
        return vec![whole_file];
    }
    let mut ranges = Vec::new();
    let mut containers = vec![root];
    while let Some(container) = containers.pop() {
        scan_items(container, source, &mut ranges, &mut containers);
    }
    ranges.sort_unstable_by_key(|range| range.start);
    ranges
}

/// The path that says where a file sits: crate-relative when the file is in a crate, else relative to the
/// repository root. Then a file is test code when it starts with `tests/`, `benches/` or `examples/`, or sits in
/// or under a module named `tests` (`foo/tests.rs`, `foo/tests/mod.rs`, `foo/tests/helpers.rs`): Rust's
/// `#[cfg(test)] mod tests;` convention, whose attribute is in another file, so the name is the only sign
/// (conservative).
pub(super) fn is_test_file(file: &ParsedFile) -> bool {
    let in_crate = file
        .name_path()
        .parent()
        .is_some_and(|parent| !parent.as_os_str().is_empty());
    let path = if in_crate {
        file.name_path()
    } else {
        file.path()
    };
    let parts = normal_parts(&path.with_extension(""));
    let Some((name, directories)) = parts.split_last() else {
        return false;
    };
    let top_level_test_directory = directories
        .first()
        .is_some_and(|first| TEST_DIRECTORIES.contains(&first.as_str()));
    top_level_test_directory
        || directories.iter().any(|directory| directory == "tests")
        || name == "tests"
}

/// Walks one item container (the file, a module, an impl, a function body) in a single pass, keeping the
/// attributes seen since the last item. Only containers are entered, never expressions, so the cost stays
/// linear in the number of items.
fn scan_items<'tree>(
    container: Node<'tree>,
    source: &str,
    ranges: &mut Vec<Range<usize>>,
    containers: &mut Vec<Node<'tree>>,
) {
    let mut pending = PendingAttributes::default();
    let mut cursor = container.walk();
    for child in container.named_children(&mut cursor) {
        match child.kind() {
            "attribute_item" => pending.add(child, source),
            "line_comment" | "block_comment" => {}
            _ => {
                let body = body(child);
                let is_test = pending.marks_as_test(child)
                    || body.is_some_and(|body| has_inner_cfg_test(body, source));
                if is_test {
                    ranges.push(pending.start.unwrap_or(child.start_byte())..child.end_byte());
                } else if let Some(body) = body {
                    containers.push(body);
                }
                pending = PendingAttributes::default();
            }
        }
    }
}

/// The attributes seen since the last item.
#[derive(Default)]
struct PendingAttributes {
    start: Option<usize>,
    cfg_test: bool,
    test_attribute: bool,
}

impl PendingAttributes {
    fn add(&mut self, attribute_item: Node, source: &str) {
        self.start.get_or_insert(attribute_item.start_byte());
        if let Some(attribute) = attribute_of(attribute_item) {
            self.cfg_test |= is_cfg_test(attribute, source);
            self.test_attribute |= is_test_attribute(attribute, source);
        }
    }

    /// `#[cfg(test)]` marks any item, a test attribute only a function.
    fn marks_as_test(&self, item: Node) -> bool {
        self.cfg_test || (self.test_attribute && item.kind() == "function_item")
    }
}

fn body(item: Node) -> Option<Node> {
    match item.kind() {
        "function_item" | "mod_item" | "impl_item" | "trait_item" => {
            item.child_by_field_name("body")
        }
        _ => None,
    }
}

fn has_inner_cfg_test(container: Node, source: &str) -> bool {
    has_inner_attribute(container, source, is_cfg_test)
}

/// Rust takes inner attributes only before the first item.
fn has_inner_attribute(container: Node, source: &str, is: impl Fn(Node, &str) -> bool) -> bool {
    let mut cursor = container.walk();
    container
        .named_children(&mut cursor)
        .take_while(|node| {
            matches!(
                node.kind(),
                "shebang" | "inner_attribute_item" | "line_comment" | "block_comment"
            )
        })
        .filter(|node| node.kind() == "inner_attribute_item")
        .any(|node| attribute_of(node).is_some_and(|attribute| is(attribute, source)))
}

/// Exactly `cfg(test)`: `cfg(not(test))` or `cfg(all(test, ...))` are not recognised (conservative).
fn is_cfg_test(attribute: Node, source: &str) -> bool {
    path_and_arguments(attribute, source).is_some_and(|(path, arguments)| {
        path == "cfg" && eq_ignoring_whitespace(&source[arguments.byte_range()], "(test)")
    })
}

/// Functions with a test attribute, unless a `#[cfg(any())]` leaves them out of every build. Only containers of items are
/// entered: a test in a function body is never run.
pub(super) fn tests(file: &ParsedFile) -> Vec<(usize, String)> {
    let source = file.source();
    let mut tests: Vec<(usize, String)> = test_functions(file)
        .into_iter()
        .filter_map(|function| name_of(function, source))
        .collect();
    tests.sort();
    tests
}

/// The functions with a test attribute, in source order, as [`tests`] finds them.
pub(super) fn test_functions(file: &ParsedFile) -> Vec<Node<'_>> {
    let source = file.source();
    let mut functions = Vec::new();
    let mut stack = vec![file.tree().root_node()];
    while let Some(container) = stack.pop() {
        if has_inner_attribute(container, source, is_left_out_of_every_build) {
            continue;
        }
        let mut cursor = container.walk();
        for item in container.named_children(&mut cursor) {
            let attributes = || attribute_items_above(item).filter_map(attribute_of);
            if attributes().any(|attribute| is_left_out_of_every_build(attribute, source)) {
                continue;
            }
            let is_test = attributes().any(|one| is_test_attribute(one, source));
            match item.kind() {
                "mod_item" => stack.extend(item.child_by_field_name("body")),
                "function_item" if is_test => functions.push(item),
                _ => {}
            }
        }
    }
    functions.sort_by_key(|function| function.start_byte());
    functions
}

fn name_of(function: Node, source: &str) -> Option<(usize, String)> {
    let name = function.child_by_field_name("name")?;
    let text = source[name.byte_range()].to_owned();
    Some((name.start_position().row + 1, text))
}

fn is_left_out_of_every_build(attribute: Node, source: &str) -> bool {
    eq_ignoring_whitespace(&source[attribute.byte_range()], "cfg(any())")
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::parse::parse_without_limits;
    use crate::{Rust, parse_source};

    #[test]
    fn tests_are_functions_with_a_test_attribute() {
        let source = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {}\n    fn helper() {}\n    #[tokio::test]\n    async fn two() {}\n    \
                      #[test]\n    #[cfg(any())]\n    fn off() {}\n}\n";
        let file = parse_source(&Rust, "src/a.rs".into(), source.to_owned()).unwrap();
        assert_eq!(tests(&file), [(4, "one".to_owned()), (7, "two".to_owned())]);
        let cases = "#[rstest]\n#[case(1)]\nfn three(#[case] n: u8) {}\n";
        let file = parse_source(&Rust, "src/a.rs".into(), cases.to_owned()).unwrap();
        assert_eq!(tests(&file), [(3, "three".to_owned())]);
        let function_with_attributes = 0..cases.len() - 1;
        assert_eq!(test_ranges(&file), [function_with_attributes]);
        let off = "#[cfg(any())]\nmod tests {\n    #[test]\n    fn one() {}\n}\nmod more {\n    #![cfg(any())]\n    #[test]\n    fn two() {}\n}\n";
        let file = parse_source(&Rust, "src/a.rs".into(), off.to_owned()).unwrap();
        assert!(tests(&file).is_empty());
        let file = parse_source(
            &Rust,
            "tests/it.rs".into(),
            "#![cfg(any())]\n#[test]\nfn x() {}\n".to_owned(),
        )
        .unwrap();
        assert!(tests(&file).is_empty());
    }

    #[test]
    fn a_long_else_if_chain_is_scanned_without_entering_expressions() {
        let branches: String = (0..8000)
            .map(|i| format!(" else if x == {i} {{ {i} }}"))
            .collect();
        let source = format!("fn f(x: u32) -> u32 {{ if x == 0 {{ 0 }}{branches} else {{ 1 }} }}");
        let file = parse_without_limits(&Rust, "src/lib.rs", source);
        assert!(test_ranges(&file).is_empty());
    }
}
