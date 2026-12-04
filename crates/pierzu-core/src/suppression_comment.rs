//! Inline suppressions: a `// pierzu-ignore <metric>[,<metric>]: <reason>` comment silences those metrics on the code
//! right below it.

use crate::{Finding, Unit, UnitKind};
use std::ops::RangeInclusive;

/// What a suppression comment starts with.
pub const SUPPRESSION_MARKER: &str = "pierzu-ignore";

/// A line comment whose text starts with `pierzu-ignore`, as the language found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuppressionComment {
    /// 1-based.
    pub line: usize,
    /// The comment's text after its comment marker (`//`).
    pub text: String,
    /// Nothing but whitespace before the comment on its line.
    pub own_line: bool,
    /// The lines of the code it suppresses: the statement, expression or item starting on the first line below
    /// the comment and the comments right under it (other suppressions, doc comments). `None` when a blank line
    /// or the end of a block comes first.
    pub code_lines: Option<RangeInclusive<usize>>,
    /// The metrics it names, or why it suppresses nothing.
    pub(crate) metrics: Result<Vec<String>, &'static str>,
}

impl SuppressionComment {
    /// `None` when `text` (a line comment's text after its marker) is not a `pierzu-ignore` comment.
    pub fn new(
        line: usize,
        text: &str,
        own_line: bool,
        code_lines: Option<RangeInclusive<usize>>,
    ) -> Option<Self> {
        let text = text.trim();
        let directive = text.strip_prefix(SUPPRESSION_MARKER)?;
        let ends_marker = directive
            .chars()
            .next()
            .is_none_or(|next| next.is_whitespace() || next == ':');
        ends_marker.then(|| Self {
            line,
            text: text.to_owned(),
            own_line,
            code_lines,
            metrics: parse_directive(directive, own_line),
        })
    }

    /// Whether it covers `finding`, whose unit is `unit`. A function starting on the code below is covered
    /// whole; a function starting further down (a method of the `impl` or class below, a nested function) is
    /// not; anything else is covered on the lines from the comment to the end of the code below.
    pub(crate) fn covers(&self, finding: &Finding, unit: Option<&Unit>) -> bool {
        let (Some(code), Ok(ids)) = (&self.code_lines, &self.metrics) else {
            return false;
        };
        let in_place = match unit.filter(|unit| unit.kind == UnitKind::Function) {
            Some(function) if (function.start_line..=function.name_line).contains(code.start()) => {
                true
            }
            Some(function) if function.start_line > *code.start() => false,
            _ => (self.line + 1..=*code.end()).contains(&finding.line()),
        };
        in_place && ids.iter().any(|id| id == finding.metric())
    }
}

/// `directive` is what follows the marker.
fn parse_directive(directive: &str, own_line: bool) -> Result<Vec<String>, &'static str> {
    if !own_line {
        return Err("a suppression must be on its own line, directly above the code");
    }
    let (ids, reason) = directive.split_once(':').unwrap_or((directive, ""));
    let ids: Vec<String> = ids
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    if ids.is_empty() {
        Err(
            "a suppression must name the metrics it suppresses: `// pierzu-ignore <metric>: <reason>`",
        )
    } else if reason.trim().is_empty() {
        Err("a suppression needs a reason: `// pierzu-ignore <metric>: <reason>`")
    } else {
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a comment alone on line 1, right above one line of code, names.
    fn metrics_of(text: &str) -> Result<Vec<String>, &'static str> {
        SuppressionComment::new(1, text, true, Some(2..=2))
            .unwrap()
            .metrics
    }

    #[test]
    fn only_pierzu_ignore_comments_are_suppressions() {
        let new = |text| SuppressionComment::new(1, text, true, Some(2..=2));
        assert!(new(" pierzu-ignore cyclomatic_complexity: r").is_some());
        assert!(new("pierzu-ignore: r").is_some());
        assert!(new(" pierzu-ignore").is_some());
        assert!(new(" pierzu-ignored cyclomatic_complexity: r").is_none());
        assert!(new(" see pierzu-ignore").is_none());
        assert!(new(" TODO").is_none());
    }

    #[test]
    fn names_one_or_more_metrics_and_a_reason() {
        let named = |list: &[&str]| Ok(list.iter().map(|id| id.to_string()).collect());
        assert_eq!(
            metrics_of(" pierzu-ignore cyclomatic_complexity: legacy"),
            named(&["cyclomatic_complexity"])
        );
        assert_eq!(
            metrics_of(" pierzu-ignore cyclomatic_complexity, panicking_shortcuts:needed"),
            named(&["cyclomatic_complexity", "panicking_shortcuts"])
        );
        assert_eq!(
            metrics_of(" pierzu-ignore cyclomatic_complexity,panicking_shortcuts : a: b"),
            named(&["cyclomatic_complexity", "panicking_shortcuts"])
        );
    }

    #[test]
    fn a_missing_reason_or_metric_is_a_problem() {
        for text in [
            " pierzu-ignore cyclomatic_complexity",
            " pierzu-ignore cyclomatic_complexity:",
            " pierzu-ignore cyclomatic_complexity:   ",
        ] {
            let problem = metrics_of(text).unwrap_err();
            assert!(problem.contains("needs a reason"), "{text}: {problem}");
        }
        for text in [" pierzu-ignore: because", " pierzu-ignore"] {
            let problem = metrics_of(text).unwrap_err();
            assert!(
                problem.contains("must name the metrics"),
                "{text}: {problem}"
            );
        }
    }

    #[test]
    fn a_comment_after_code_is_a_problem() {
        let trailing = SuppressionComment::new(
            3,
            " pierzu-ignore panicking_shortcuts: ok",
            false,
            Some(4..=4),
        )
        .unwrap();
        assert!(trailing.metrics.unwrap_err().contains("on its own line"));
    }
}
