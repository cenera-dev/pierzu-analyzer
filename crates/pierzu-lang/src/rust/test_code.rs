//! Which parts of a Rust file are test code (spec §1.1).

use pierzu_core::ParsedFile;
use std::ops::Range;
use std::path::Component;
use tree_sitter::Node;

const TEST_DIRECTORIES: &[&str] = &["tests", "benches", "examples"];

/// The whole file when it is a test file (see [`is_test_file`]); otherwise every item under `#[cfg(test)]` or
/// starting with `#![cfg(test)]`, and every function with a test attribute (`#[test]`, `#[tokio::test]`, any
/// attribute whose path ends in `test`), from its first attribute to its end.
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
fn is_test_file(file: &ParsedFile) -> bool {
    let in_crate = file
        .name_path()
        .parent()
        .is_some_and(|parent| !parent.as_os_str().is_empty());
    let path = if in_crate {
        file.name_path()
    } else {
        file.path()
    };
    let without_extension = path.with_extension("");
    let parts: Vec<&str> = without_extension
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    let Some((_, directories)) = parts.split_last() else {
        return false;
    };
    let top_level_test_directory = directories
        .first()
        .is_some_and(|first| TEST_DIRECTORIES.contains(first));
    top_level_test_directory || directories.contains(&"tests") || parts.last() == Some(&"tests")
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
    let mut attributes_start = None;
    let mut cfg_test = false;
    let mut test_attribute = false;
    let mut cursor = container.walk();
    for child in container.named_children(&mut cursor) {
        match child.kind() {
            "attribute_item" => {
                attributes_start.get_or_insert(child.start_byte());
                if let Some(attribute) = attribute_of(child) {
                    cfg_test |= is_cfg_test(attribute, source);
                    test_attribute |= ends_in_test(attribute, source);
                }
            }
            "line_comment" | "block_comment" => {}
            _ => {
                // `#[cfg(test)]` marks any item, a test attribute only a function.
                let body = body(child);
                let is_test = cfg_test
                    || (test_attribute && child.kind() == "function_item")
                    || body.is_some_and(|body| has_inner_cfg_test(body, source));
                if is_test {
                    ranges.push(attributes_start.unwrap_or(child.start_byte())..child.end_byte());
                } else if let Some(body) = body {
                    containers.push(body);
                }
                attributes_start = None;
                cfg_test = false;
                test_attribute = false;
            }
        }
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
        .any(|node| attribute_of(node).is_some_and(|attribute| is_cfg_test(attribute, source)))
}

fn attribute_of(attribute_item: Node) -> Option<Node> {
    let mut cursor = attribute_item.walk();
    attribute_item
        .named_children(&mut cursor)
        .find(|child| child.kind() == "attribute")
}

/// Exactly `cfg(test)`: `cfg(not(test))` or `cfg(all(test, ...))` are not recognised (conservative).
fn is_cfg_test(attribute: Node, source: &str) -> bool {
    let is_cfg = attribute
        .named_child(0)
        .is_some_and(|path| &source[path.byte_range()] == "cfg");
    is_cfg
        && attribute
            .child_by_field_name("arguments")
            .is_some_and(|arguments| {
                source[arguments.byte_range()]
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .eq("(test)".chars())
            })
}

fn ends_in_test(attribute: Node, source: &str) -> bool {
    let last_segment = attribute.named_child(0).and_then(|path| match path.kind() {
        "identifier" => Some(path),
        "scoped_identifier" => path.child_by_field_name("name"),
        _ => None,
    });
    last_segment.is_some_and(|segment| &source[segment.byte_range()] == "test")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rust, parse_source};

    #[test]
    fn a_long_else_if_chain_is_scanned_without_entering_expressions() {
        let branches: String = (0..8000)
            .map(|i| format!(" else if x == {i} {{ {i} }}"))
            .collect();
        let source = format!("fn f(x: u32) -> u32 {{ if x == 0 {{ 0 }}{branches} else {{ 1 }} }}");
        let file = parse_source(&Rust, "src/lib.rs".into(), source).unwrap();
        assert!(test_ranges(&file).is_empty());
    }
}
