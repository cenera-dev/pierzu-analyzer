//! Rust tests that don't run: ignored test functions and commented-out test attributes.

use super::attributes::{
    attribute_items_above, attribute_of, elements, is_test_attribute, path, path_and_arguments,
};
use crate::walk::{descendants, starts_its_line};
use crate::{Skip, SkippedTest};
use pierzu_core::ParsedFile;
use tree_sitter::Node;

pub(super) fn skipped_tests(file: &ParsedFile) -> Vec<SkippedTest> {
    let source = file.source();
    let mut found = Vec::new();
    for node in descendants(file.tree().root_node()) {
        match node.kind() {
            "line_comment" => {
                let comment = source[node.byte_range()].trim_end();
                if is_commented_out_test(comment) && starts_its_line(node, source) {
                    found.push(SkippedTest::at(node, comment, Skip::CommentedOut));
                }
            }
            "function_item" => found.extend(ignored_test(node, source)),
            _ => {}
        }
    }
    // An ignored test is found at its function, after the comments between its attributes.
    found.sort_by_key(|skipped| skipped.line);
    found
}

/// `^\s*//\s*#\[(tokio::)?test\]` (spec EH-03), applied literally: `/// #[test]` and
/// `// #[tokio::test(flavor = "..")]` don't match.
fn is_commented_out_test(comment: &str) -> bool {
    comment
        .strip_prefix("//")
        .and_then(|rest| rest.trim_start().strip_prefix("#["))
        .map(|rest| rest.strip_prefix("tokio::").unwrap_or(rest))
        .is_some_and(|rest| rest.starts_with("test]"))
}

/// Each `#[ignore]` (or `#[ignore = "reason"]`) on a function that also has a test attribute, in any order.
fn ignored_test(function: Node, source: &str) -> Vec<SkippedTest> {
    let attributes =
        || attribute_items_above(function).filter_map(|item| Some((item, attribute_of(item)?)));
    let is_test = attributes().any(|(_, attribute)| is_test_attribute(attribute, source));
    let Some(name) = function.child_by_field_name("name").filter(|_| is_test) else {
        return Vec::new();
    };
    let key = &source[name.byte_range()];
    attributes()
        .filter(|&(_, attribute)| is_ignore(attribute, source))
        .map(|(item, attribute)| SkippedTest {
            reason: reason(attribute, source),
            ..SkippedTest::at(item, key, Skip::Ignored)
        })
        .collect()
}

/// `#[ignore]`, `#[ignore = ".."]`, or either inside `#[cfg_attr(condition, ..)]`.
fn is_ignore(attribute: Node, source: &str) -> bool {
    match path_and_arguments(attribute, source) {
        Some(("cfg_attr", arguments)) => elements(arguments).iter().skip(1).any(|element| {
            element
                .first()
                .is_some_and(|first| &source[first.byte_range()] == "ignore")
        }),
        _ => path(attribute, source) == Some("ignore"),
    }
}

/// The text of `#[ignore = "text"]` (or a raw `r"text"`), escapes as written.
fn reason(attribute: Node, source: &str) -> Option<String> {
    let value = attribute.child_by_field_name("value")?;
    let text = match value.kind() {
        // A plain string's content is split around its escapes; a raw string has one content node.
        "raw_string_literal" => &source[value.named_child(0)?.byte_range()],
        _ => source[value.byte_range()]
            .strip_prefix('"')?
            .strip_suffix('"')?,
    };
    Some(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rust, parse_source};

    /// `line key (reason) how` per skipped test.
    fn skipped(source: &str) -> Vec<String> {
        let file = parse_source(&Rust, "a.rs".into(), source.to_owned()).unwrap();
        skipped_tests(&file)
            .into_iter()
            .map(|found| {
                format!(
                    "{} {} ({}) {:?}",
                    found.line,
                    found.key,
                    found.reason.unwrap_or_default(),
                    found.how
                )
            })
            .collect()
    }

    #[test]
    fn ignored_tests_are_found_with_their_reason() {
        let source = r###"#[ignore = "needs \"net\""]
// note
#[tokio::test]
async fn a() {}

#[ignore]
fn helper() {}

#[test]
#[cfg_attr(windows, ignore = "flaky")]
fn b() {}

#[ignore = r##"raw "#"##]
// #[test]
#[test]
fn c() {}
"###;
        assert_eq!(
            skipped(source),
            [
                r#"1 a (needs \"net\") Ignored"#,
                "10 b () Ignored",
                r##"13 c (raw "#) Ignored"##,
                "14 // #[test] () CommentedOut",
            ]
        );
    }

    #[test]
    fn commented_out_tests_match_the_pattern_literally() {
        let source = "  // #[test]\nfn f() {} // #[test]\n//#[tokio::test]\n/// #[test]\n// #[tokio::test(flavor = \"x\")]\n// #[test_case(1)]\n";
        assert_eq!(
            skipped(source),
            [
                "1 // #[test] () CommentedOut",
                "3 //#[tokio::test] () CommentedOut"
            ]
        );
    }
}
