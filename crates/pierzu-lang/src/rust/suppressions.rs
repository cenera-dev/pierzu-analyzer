//! Rust lint suppressions: `#[allow(..)]` and `#[expect(..)]`, also inside `#[cfg_attr(.., allow(..))]`.

use super::attributes::{attribute_of, path_and_arguments};
use super::units::is_crate_root;
use crate::walk::descendants;
use crate::{LintSuppression, SuppressionKind};
use pierzu_core::ParsedFile;
use tree_sitter::Node;

/// One suppression per lint listed. An inner attribute at the top of a crate root is crate-wide; otherwise
/// `clippy::*`, `warnings`, `dead_code`, `unused` and `unused_*` hide problems; the rest (lint groups too) is
/// other lints. Attributes inside macros are token trees, not attributes, so they are never seen.
pub(super) fn lint_suppressions(file: &ParsedFile) -> Vec<LintSuppression> {
    let source = file.source();
    let root = file.tree().root_node();
    let crate_root = is_crate_root(file.name_path());
    let mut found = Vec::new();
    for item in descendants(root) {
        let inner = match item.kind() {
            "attribute_item" => false,
            "inner_attribute_item" => true,
            _ => continue,
        };
        let crate_wide = crate_root && inner && item.parent() == Some(root);
        let line = item.start_position().row + 1;
        let lints = attribute_of(item)
            .and_then(|attribute| path_and_arguments(attribute, source))
            .map_or_else(Vec::new, |(path, arguments)| {
                lints_in(path, arguments, source)
            });
        found.extend(lints.into_iter().map(|lint| LintSuppression {
            line,
            kind: if crate_wide {
                SuppressionKind::CrateWide
            } else {
                kind_of(&lint)
            },
            lint,
        }));
    }
    found
}

fn kind_of(lint: &str) -> SuppressionKind {
    let hides_problems = lint.starts_with("clippy::")
        || lint == "warnings"
        || lint == "dead_code"
        || lint == "unused"
        || lint.starts_with("unused_");
    if hides_problems {
        SuppressionKind::Problem
    } else {
        SuppressionKind::Other
    }
}

/// The lints that the attribute `name(arguments)` switches off. Only the exact paths `allow` and `expect` count
/// (`my_tool::allow` is another attribute); in `cfg_attr(condition, attributes..)` every attribute after the
/// condition is read the same way.
fn lints_in(name: &str, arguments: Node, source: &str) -> Vec<String> {
    match name {
        "allow" | "expect" => elements(arguments)
            .iter()
            .filter_map(|element| path_text(element, source))
            .collect(),
        "cfg_attr" => elements(arguments)
            .iter()
            .skip(1)
            .flat_map(|element| match element.split_last() {
                Some((arguments, path)) if arguments.kind() == "token_tree" => {
                    path_text(path, source)
                        .map_or_else(Vec::new, |name| lints_in(&name, *arguments, source))
                }
                _ => Vec::new(),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The comma-separated elements of a token tree, each as its tokens and nested token trees.
fn elements(token_tree: Node) -> Vec<Vec<Node>> {
    let mut cursor = token_tree.walk();
    let children: Vec<Node> = token_tree.children(&mut cursor).collect();
    let inside = children
        .get(1..children.len().saturating_sub(1))
        .unwrap_or_default();
    inside
        .split(|token| token.kind() == ",")
        .filter(|element| !element.is_empty())
        .map(<[Node]>::to_vec)
        .collect()
}

/// `a::b` when `tokens` are only identifiers and `::`; `None` for anything else (`reason = ".."`).
fn path_text(tokens: &[Node], source: &str) -> Option<String> {
    let is_path = !tokens.is_empty()
        && tokens
            .iter()
            .all(|token| matches!(token.kind(), "identifier" | "::"));
    is_path.then(|| {
        tokens
            .iter()
            .map(|token| &source[token.byte_range()])
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rust, parse_source};

    fn lints(path: &str, source: &str) -> Vec<(usize, String, SuppressionKind)> {
        let file = parse_source(&Rust, path.into(), source.to_owned())
            .unwrap()
            .with_name_path(path.into());
        lint_suppressions(&file)
            .into_iter()
            .map(|found| (found.line, found.lint, found.kind))
            .collect()
    }

    #[test]
    fn every_listed_lint_is_one_suppression() {
        let source = "#[allow(dead_code, clippy::all)]\n#[allow(warnings, nonstandard_style)]\n#[expect(non_camel_case_types, reason = \"ffi\")]\nstruct s;\n";
        assert_eq!(
            lints("a.rs", source),
            [
                (1, "dead_code".to_owned(), SuppressionKind::Problem),
                (1, "clippy::all".to_owned(), SuppressionKind::Problem),
                (2, "warnings".to_owned(), SuppressionKind::Problem),
                (2, "nonstandard_style".to_owned(), SuppressionKind::Other),
                (3, "non_camel_case_types".to_owned(), SuppressionKind::Other),
            ]
        );
    }

    #[test]
    fn cfg_attr_attributes_are_read_after_the_condition() {
        let source = "#[cfg_attr(all(unix, allow), cfg_attr(test, allow(unused_mut)), derive(Debug))]\nstruct S;\n";
        assert_eq!(
            lints("a.rs", source),
            [(1, "unused_mut".to_owned(), SuppressionKind::Problem)]
        );
    }

    #[test]
    fn only_top_level_inner_attributes_of_a_crate_root_are_crate_wide() {
        let source = "#![allow(missing_docs)]\nmod m {\n    #![allow(unused)]\n}\n";
        let kinds = |path| {
            lints(path, source)
                .into_iter()
                .map(|(_, _, kind)| kind)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds("src/lib.rs"),
            [SuppressionKind::CrateWide, SuppressionKind::Problem]
        );
        assert_eq!(
            kinds("src/other.rs"),
            [SuppressionKind::Other, SuppressionKind::Problem]
        );
        assert_eq!(kinds("src/mod.rs"), kinds("src/other.rs"));
        assert_eq!(kinds("src/bin/tool.rs"), kinds("src/lib.rs"));
    }
}
