//! C++ lint suppressions: warning pragmas and clang-tidy `NOLINT` comments (spec C4).

use crate::walk::descendants;
use crate::{Cpp, Language, LintSuppression, SuppressionKind};
use pierzu_core::ParsedFile;
use tree_sitter::Node;

/// `#pragma warning(disable|suppress: ..)`, `#pragma GCC|clang diagnostic ignored ".."`, the same through
/// `_Pragma("..")` and `__pragma(..)` (one per warning listed), and `NOLINT`, `NOLINTNEXTLINE`, `NOLINTBEGIN`
/// comments (one per check listed, or one for the marker). All hide problems: C++ warning names don't say which
/// ones matter less.
pub(super) fn lint_suppressions(file: &ParsedFile) -> Vec<LintSuppression> {
    let source = file.source();
    let mut found = Vec::new();
    for node in descendants(file.tree().root_node()) {
        let text = |node: Node, field| {
            node.child_by_field_name(field)
                .map(|n| &source[n.byte_range()])
        };
        let lints = match node.kind() {
            // The grammar keeps the rest of a preprocessor line, its trailing comment included, as text.
            "preproc_arg" => {
                let (code, comment) = without_comment(&source[node.byte_range()]);
                let in_pragma = node.parent().is_some_and(|line| {
                    line.kind() == "preproc_call" && text(line, "directive").is_some_and(is_pragma)
                });
                let mut lints = if in_pragma {
                    pragma_warnings(code)
                } else {
                    operator_pragmas(code)
                };
                lints.extend(comment.map(nolint_checks).unwrap_or_default());
                lints
            }
            "call_expression"
                if text(node, "function")
                    .is_some_and(|name| matches!(name, "_Pragma" | "__pragma")) =>
            {
                operator_pragmas(&source[node.byte_range()])
            }
            _ if Cpp.is_comment(node) => nolint_checks(&source[node.byte_range()]),
            _ => continue,
        };
        let line = node.start_position().row + 1;
        found.extend(lints.into_iter().map(|lint| LintSuppression {
            line,
            lint,
            kind: SuppressionKind::Problem,
        }));
    }
    found
}

fn is_pragma(directive: &str) -> bool {
    directive
        .chars()
        .filter(|c| !c.is_whitespace())
        .eq("#pragma".chars())
}

/// The code of a preprocessor line and its trailing comment, if any.
fn without_comment(line: &str) -> (&str, Option<&str>) {
    let start = ["//", "/*"]
        .iter()
        .filter_map(|marker| line.find(marker))
        .min();
    match start {
        Some(start) => (&line[..start], Some(&line[start..])),
        None => (line, None),
    }
}

/// The warnings of every `_Pragma("..")` and `__pragma(..)` in `code`.
fn operator_pragmas(code: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    for (operator, argument) in [
        ("_Pragma(", string_argument as fn(&str) -> Option<String>),
        ("__pragma(", balanced_argument),
    ] {
        for (at, _) in code.match_indices(operator) {
            let rest = &code[at + operator.len()..];
            warnings.extend(
                argument(rest)
                    .map(|pragma| pragma_warnings(&pragma))
                    .unwrap_or_default(),
            );
        }
    }
    warnings
}

/// The text of the string literal `rest` starts with, `\"` and `\\` unescaped.
fn string_argument(rest: &str) -> Option<String> {
    let mut chars = rest.trim_start().strip_prefix('"')?.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(text),
            '\\' => text.push(chars.next()?),
            _ => text.push(c),
        }
    }
    None
}

/// `rest` up to the `)` that closes the parenthesis before it.
fn balanced_argument(rest: &str) -> Option<String> {
    let mut depth = 0usize;
    for (at, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(rest[..at].to_owned()),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The warnings a pragma's argument turns off: MSVC `warning(disable: 4244 4267; once: 4385)` lists numbers per
/// specifier (`disable` and `suppress` turn them off), GCC and Clang `diagnostic ignored "-Wshadow"` name them in
/// strings.
fn pragma_warnings(argument: &str) -> Vec<String> {
    if let Some(list) = argument
        .trim()
        .strip_prefix("warning")
        .and_then(|rest| rest.trim().strip_prefix('('))
        .and_then(|rest| rest.trim_end().strip_suffix(')'))
    {
        return list
            .split(';')
            .filter_map(|clause| clause.split_once(':'))
            .filter(|(specifier, _)| matches!(specifier.trim(), "disable" | "suppress"))
            .flat_map(|(_, numbers)| numbers.split_whitespace().map(str::to_owned))
            .collect();
    }
    let mut words = argument
        .split(|c: char| c.is_whitespace() || c == '"')
        .filter(|word| !word.is_empty());
    let ignored = matches!(words.next(), Some("GCC" | "clang"))
        && words.next() == Some("diagnostic")
        && words.next() == Some("ignored");
    if !ignored {
        return Vec::new();
    }
    argument
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|warning| !warning.is_empty())
        .map(str::to_owned)
        .collect()
}

const MARKER: &str = "NOLINT";
const MARKER_SUFFIXES: &[&str] = &["NEXTLINE", "BEGIN", ""];

/// The checks a comment's no-lint markers switch off: each name in `NOLINT(a, b)`, or the marker itself when it
/// lists none. `NOLINTEND` closes a region and is not counted.
fn nolint_checks(comment: &str) -> Vec<String> {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut checks = Vec::new();
    for (at, _) in comment.match_indices(MARKER) {
        if comment[..at].ends_with(is_word) {
            continue;
        }
        let after = &comment[at + MARKER.len()..];
        let Some(suffix) = MARKER_SUFFIXES.iter().find(|suffix| {
            after.starts_with(*suffix) && !after[suffix.len()..].starts_with(is_word)
        }) else {
            continue;
        };
        let rest = &after[suffix.len()..];
        let listed: Vec<String> = rest
            .strip_prefix('(')
            .and_then(|list| list.split_once(')'))
            .map(|(list, _)| {
                list.split(',')
                    .map(str::trim)
                    .filter(|check| !check.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        if listed.is_empty() {
            checks.push(format!("{MARKER}{suffix}"));
        } else {
            checks.extend(listed);
        }
    }
    checks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, parse_source};

    /// `line lint` per suppression.
    fn lints(source: &str) -> Vec<String> {
        let file = parse_source(&Cpp, "a.cpp".into(), source.to_owned()).unwrap();
        lint_suppressions(&file)
            .into_iter()
            .map(|found| format!("{} {}", found.line, found.lint))
            .collect()
    }

    #[test]
    fn msvc_pragmas_list_numbers_per_specifier() {
        assert_eq!(
            pragma_warnings("warning( disable : 4244 4267 ; once: 4385; suppress:4996 )"),
            ["4244", "4267", "4996"]
        );
        assert!(pragma_warnings("warning(push)").is_empty());
        assert!(pragma_warnings("warning(default: 4996)").is_empty());
    }

    #[test]
    fn gcc_and_clang_pragmas_name_ignored_warnings() {
        assert_eq!(
            pragma_warnings("GCC diagnostic ignored \"-Wshadow\""),
            ["-Wshadow"]
        );
        assert_eq!(
            pragma_warnings("clang  diagnostic ignored\"-Wa\" \"-Wb\""),
            ["-Wa", "-Wb"]
        );
        assert!(pragma_warnings("GCC diagnostic warning \"-Wshadow\"").is_empty());
        assert!(pragma_warnings("once").is_empty());
    }

    #[test]
    fn a_trailing_comment_is_not_part_of_the_pragma_but_can_hold_markers() {
        let source = "#pragma warning(disable: 4996) // legacy \"api\"\n\
                      #pragma GCC diagnostic ignored \"-Wshadow\" /* see \"docs\" */\n\
                      #define BUF 1024 // NOLINT(macro-usage)\n\
                      #pragma once // NOLINT\n";
        assert_eq!(
            lints(source),
            ["1 4996", "2 -Wshadow", "3 macro-usage", "4 NOLINT"]
        );
    }

    #[test]
    fn pragma_operators_count_like_pragmas() {
        let source = "_Pragma(\"GCC diagnostic ignored \\\"-Wshadow\\\"\")\n\
                      #define QUIET __pragma(warning(suppress: 4244 4267))\n";
        assert_eq!(lints(source), ["1 -Wshadow", "2 4244", "2 4267"]);
    }

    #[test]
    fn nolint_markers_give_their_checks_or_themselves() {
        assert_eq!(nolint_checks("// NOLINT"), ["NOLINT"]);
        assert_eq!(nolint_checks("/* NOLINT(a, b ) */"), ["a", "b"]);
        assert_eq!(nolint_checks("// NOLINTNEXTLINE()"), ["NOLINTNEXTLINE"]);
        assert_eq!(nolint_checks("// NOLINTBEGIN(x)"), ["x"]);
        for ignored in ["// NOLINTEND(x)", "// XNOLINT", "// NOLINTED", "// no lint"] {
            assert!(nolint_checks(ignored).is_empty(), "{ignored}");
        }
    }
}
