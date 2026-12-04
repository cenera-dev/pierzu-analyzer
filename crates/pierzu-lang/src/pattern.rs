//! Presence rules as tree-sitter queries: each language describes what a rule matches in its own grammar
//! (`queries/<language>/<rule>.scm`), so the metric reporting the matches never names a node kind.

use crate::{LANGUAGES, Language, next_outside_subtree};
use pierzu_core::{CodeRegion, ParsedFile, Severity};
use regex::Regex;
use std::ops::Range;
use std::sync::OnceLock;
use streaming_iterator::StreamingIterator;
use tree_sitter::{CaptureQuantifier, Node, Query, QueryCapture, QueryCursor, QueryPredicateArg};

/// A presence rule a language can describe with a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pattern {
    /// Unsafe code and casts that can break types or truncate values.
    UnsafeCode,
    /// Errors and exceptions thrown away without being looked at.
    SwallowedErrors,
    /// Calls that crash the program instead of handling an error.
    PanickingShortcuts,
    /// Unfinished code (`todo!`, "not implemented" throws) and marker comments.
    Stubs,
}

impl Pattern {
    /// In [`index`](Self::index) order.
    pub const ALL: [Self; 4] = [
        Self::UnsafeCode,
        Self::SwallowedErrors,
        Self::PanickingShortcuts,
        Self::Stubs,
    ];

    /// The pattern's position in [`ALL`](Self::ALL).
    fn index(self) -> usize {
        match self {
            Self::UnsafeCode => 0,
            Self::SwallowedErrors => 1,
            Self::PanickingShortcuts => 2,
            Self::Stubs => 3,
        }
    }
}

/// The query source of `pattern` in `queries/<language>/` of this crate. A macro because `include_str!` only takes
/// a literal path; the file of each pattern is named once, here. A language using it ships a query for every
/// pattern.
macro_rules! pattern_sources {
    ($language:literal, $pattern:expr) => {
        match $pattern {
            $crate::Pattern::UnsafeCode => pattern_sources!(@file $language, "unsafe_code"),
            $crate::Pattern::SwallowedErrors => pattern_sources!(@file $language, "swallowed_errors"),
            $crate::Pattern::PanickingShortcuts => {
                pattern_sources!(@file $language, "panicking_shortcuts")
            }
            $crate::Pattern::Stubs => pattern_sources!(@file $language, "stubs"),
        }
    };
    (@file $language:literal, $rule:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/queries/", $language, "/", $rule, ".scm"))
    };
}
pub(crate) use pattern_sources;

/// One match of a [`Pattern`] in a subtree.
#[derive(Debug, Clone)]
pub struct PatternMatch<'a> {
    /// The reported node: the finding points at its first line.
    pub node: Node<'a>,
    /// What tells this match apart from others in the same unit (the `@key` captures' text, else the node's).
    pub key: String,
    /// The called function's path, name by name (`self.tx.send` → `["self", "tx", "send"]`), without generic
    /// arguments or comments, when the pattern captures one.
    pub callee: Option<Vec<&'a str>>,
    pub severity: Severity,
    pub message: &'a str,
}

/// A compiled pattern query.
///
/// Each query pattern captures the reported node as `@match` and sets the finding's `severity` (`"Info"`,
/// `"Warning"` or `"Error"`) and `message` with `#set!`. Optional captures: `@key` (the text that tells the match
/// apart in the fingerprint when `@match` is large, e.g. a whole `unsafe fn`; several are joined) and `@callee`
/// (the called function, for rules that let users skip calls by name). A pattern capturing `@exclude` instead
/// marks code whose matches are dropped (Rust `const` initializers for panics), one capturing `@include` code
/// inside such code whose matches are kept again (a closure in a `static`, which runs when the program does):
/// the innermost of them decides. Captures starting with `_` are free for predicates. Besides tree-sitter's
/// text predicates, `(#has-descendant? @capture "kind" "regex")` keeps a match (or a mark) only when a node of that
/// kind somewhere inside the capture, nested functions included, has text matching the regex (queries alone match
/// direct children only).
#[derive(Debug)]
pub struct PatternQuery {
    language: &'static dyn Language,
    query: Query,
    /// The query with only its `@exclude` and `@include` patterns, run on the ancestors of the searched code; `None`
    /// when nothing can be excluded.
    marks_query: Option<Query>,
    /// What each query pattern does.
    roles: Vec<Role>,
    captures: Captures,
}

#[derive(Debug)]
struct Captures {
    matched: Option<u32>,
    key: Option<u32>,
    callee: Option<u32>,
    exclude: Option<u32>,
    include: Option<u32>,
}

#[derive(Debug)]
struct Role {
    kind: RoleKind,
    descendant: Option<Descendant>,
}

#[derive(Debug)]
enum RoleKind {
    Report(Report),
    Exclude,
    Include,
}

#[derive(Debug)]
struct Report {
    severity: Severity,
    message: Box<str>,
}

/// A `#has-descendant?` condition.
#[derive(Debug)]
struct Descendant {
    capture: u32,
    kind: Box<str>,
    text: Regex,
}

impl Descendant {
    fn holds(&self, captures: &[QueryCapture], source: &str) -> bool {
        captured(captures, Some(self.capture)).any(|node| {
            let mut cursor = node.walk();
            let mut more = true;
            while more {
                let inner = cursor.node();
                if inner.kind() == &*self.kind && self.text.is_match(&source[inner.byte_range()]) {
                    return true;
                }
                more = cursor.goto_first_child() || next_outside_subtree(&mut cursor, node);
            }
            false
        })
    }
}

impl PatternQuery {
    /// Compiles `source` for `language` and checks the conventions above.
    pub fn new(language: &'static dyn Language, source: &str) -> Result<Self, String> {
        let compile = || Query::new(&language.grammar(), source).map_err(|error| error.to_string());
        let query = compile()?;
        let capture = |name| query.capture_index_for_name(name);
        let captures = Captures {
            matched: capture("match"),
            key: capture("key"),
            callee: capture("callee"),
            exclude: capture("exclude"),
            include: capture("include"),
        };
        let roles: Vec<Role> = (0..query.pattern_count())
            .map(|pattern| role(&query, pattern, &captures))
            .collect::<Result<_, _>>()?;
        let marks_query = if captures.exclude.is_some() {
            let mut marks_query = compile()?;
            for (pattern, role) in roles.iter().enumerate() {
                if matches!(role.kind, RoleKind::Report(..)) {
                    marks_query.disable_pattern(pattern);
                }
            }
            Some(marks_query)
        } else {
            None
        };
        Ok(Self {
            language,
            query,
            marks_query,
            roles,
            captures,
        })
    }

    /// The matches of `file` starting in `code`, in source order, without those inside excluded code.
    pub fn matches<'a>(&'a self, file: &'a ParsedFile, code: &CodeRegion) -> Vec<PatternMatch<'a>> {
        let source = file.source();
        let span = code.span();
        let root = file.tree().root_node();
        let around = root
            .descendant_for_byte_range(span.start, span.end)
            .unwrap_or(root);
        let mut marked = self.marks_around(around, source);
        let mut candidates = Vec::new();
        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(span.clone());
        let mut matches = cursor.matches(&self.query, around, source.as_bytes());
        while let Some(found) = matches.next() {
            let captures = found.captures();
            let role = &self.roles[found.pattern_index];
            if !role.holds(captures, source) {
                continue;
            }
            match &role.kind {
                RoleKind::Report(report) => candidates.push((captures.to_vec(), report)),
                kind => marked.extend(self.marks(kind, captures)),
            }
        }
        let mut found: Vec<PatternMatch> = candidates
            .into_iter()
            .filter_map(|(captures, report)| {
                let node = captured(&captures, self.captures.matched).next()?;
                let start = node.start_byte();
                (code.contains(start) && !is_excluded(&marked, start))
                    .then(|| self.pattern_match(node, &captures, report, source))
            })
            .collect();
        found.sort_by_key(|found| (found.node.start_byte(), found.node.end_byte()));
        found
    }

    fn pattern_match<'a>(
        &'a self,
        node: Node<'a>,
        captures: &[QueryCapture<'a>],
        report: &'a Report,
        source: &'a str,
    ) -> PatternMatch<'a> {
        let text = |node: Node| &source[node.byte_range()];
        let keys: Vec<&str> = captured(captures, self.captures.key).map(text).collect();
        let key = if keys.is_empty() {
            text(node).to_owned()
        } else {
            keys.join(" ")
        };
        PatternMatch {
            node,
            key,
            callee: captured(captures, self.captures.callee)
                .next()
                .map(|callee| self.call_path(callee, source)),
            severity: report.severity,
            message: &report.message,
        }
    }

    fn call_path<'a>(&self, callee: Node, source: &'a str) -> Vec<&'a str> {
        let mut names = Vec::new();
        let mut cursor = callee.walk();
        let mut more = true;
        while more {
            let node = cursor.node();
            let skipped =
                self.language.is_comment(node) || self.language.syntax().is_type_arguments(node);
            if !skipped && node.is_named() && node.child_count() == 0 {
                names.push(&source[node.byte_range()]);
            }
            more = (!skipped && cursor.goto_first_child())
                || next_outside_subtree(&mut cursor, callee);
        }
        names
    }

    /// The code marked by patterns that start at an ancestor of `node` (a Rust `const` initializer around a nested
    /// function), as `(range, excluded)`.
    fn marks_around(&self, node: Node, source: &str) -> Vec<(Range<usize>, bool)> {
        let mut marked = Vec::new();
        let Some(marks_query) = &self.marks_query else {
            return marked;
        };
        let mut cursor = QueryCursor::new();
        cursor.set_max_start_depth(Some(0));
        for ancestor in std::iter::successors(node.parent(), Node::parent) {
            let mut matches = cursor.matches(marks_query, ancestor, source.as_bytes());
            while let Some(found) = matches.next() {
                let role = &self.roles[found.pattern_index];
                if role.holds(found.captures(), source) {
                    marked.extend(self.marks(&role.kind, found.captures()));
                }
            }
        }
        marked
    }

    /// The `(range, excluded)` of the code a match of an `@exclude` / `@include` pattern marks.
    fn marks<'b>(
        &self,
        kind: &RoleKind,
        captures: &'b [QueryCapture],
    ) -> impl Iterator<Item = (Range<usize>, bool)> + 'b {
        let (index, excluded) = match kind {
            RoleKind::Exclude => (self.captures.exclude, true),
            RoleKind::Include => (self.captures.include, false),
            RoleKind::Report(..) => (None, false),
        };
        captured(captures, index).map(move |node| (node.byte_range(), excluded))
    }
}

/// Whether the innermost marked code around `start` is excluded code.
fn is_excluded(marked: &[(Range<usize>, bool)], start: usize) -> bool {
    marked
        .iter()
        .filter(|(range, _)| range.contains(&start))
        .max_by_key(|(range, _)| range.start)
        .is_some_and(|(_, excluded)| *excluded)
}

/// The nodes of `captures` captured as `index`.
fn captured<'a, 'tree>(
    captures: &'a [QueryCapture<'tree>],
    index: Option<u32>,
) -> impl Iterator<Item = Node<'tree>> + 'a {
    captures
        .iter()
        .filter(move |capture| Some(capture.index) == index)
        .map(|capture| capture.node)
}

impl Role {
    fn holds(&self, captures: &[QueryCapture], source: &str) -> bool {
        self.descendant
            .as_ref()
            .is_none_or(|descendant| descendant.holds(captures, source))
    }
}

/// What pattern `index` does: report a finding (with the severity and message it sets) or mark code.
fn role(query: &Query, index: usize, captures: &Captures) -> Result<Role, String> {
    let problem = |what: &str| Err(format!("query pattern {index}: {what}"));
    let descendant = match descendant_condition(query, index) {
        Ok(descendant) => descendant,
        Err(what) => return problem(what),
    };
    let quantifier = |capture: Option<u32>| {
        capture
            .and_then(|capture| usize::try_from(capture).ok())
            .and_then(|capture| query.capture_quantifiers(index).get(capture).copied())
            .unwrap_or(CaptureQuantifier::Zero)
    };
    let property = |key: &str| {
        query
            .property_settings(index)
            .iter()
            .find(|property| &*property.key == key)
            .and_then(|property| property.value.as_deref())
    };
    if quantifier(captures.exclude) != CaptureQuantifier::Zero {
        return Ok(Role {
            kind: RoleKind::Exclude,
            descendant,
        });
    }
    if quantifier(captures.include) != CaptureQuantifier::Zero {
        return Ok(Role {
            kind: RoleKind::Include,
            descendant,
        });
    }
    if quantifier(captures.matched) != CaptureQuantifier::One {
        return problem("must capture exactly one @match (or @exclude / @include)");
    }
    let Some(severity) = property("severity").and_then(Severity::from_name) else {
        return problem("needs (#set! severity \"Info\" | \"Warning\" | \"Error\")");
    };
    let Some(message) = property("message") else {
        return problem("needs (#set! message \"...\")");
    };
    Ok(Role {
        kind: RoleKind::Report(Report {
            severity,
            message: message.into(),
        }),
        descendant,
    })
}

/// The `#has-descendant?` condition of pattern `index`, the only predicate Pierzu reads (at most one).
fn descendant_condition(query: &Query, index: usize) -> Result<Option<Descendant>, &'static str> {
    let mut descendant = None;
    for predicate in query.general_predicates(index) {
        match (&*predicate.operator, &predicate.args[..]) {
            (
                "has-descendant?",
                [
                    QueryPredicateArg::Capture(capture),
                    QueryPredicateArg::String(kind),
                    QueryPredicateArg::String(text),
                ],
            ) if descendant.is_none() => {
                let text = Regex::new(text).map_err(|_| "bad regex in #has-descendant?")?;
                descendant = Some(Descendant {
                    capture: *capture,
                    kind: kind.clone(),
                    text,
                });
            }
            _ => return Err("unknown predicate"),
        }
    }
    Ok(descendant)
}

/// The query for `pattern` in `language` (one of [`LANGUAGES`]), compiled on first use. `None` when the language
/// doesn't describe the pattern (or its query is broken, which a test rules out).
pub fn pattern_query(language: &dyn Language, pattern: Pattern) -> Option<&'static PatternQuery> {
    static COMPILED: OnceLock<Vec<Vec<Option<PatternQuery>>>> = OnceLock::new();
    let all = COMPILED.get_or_init(|| {
        LANGUAGES
            .iter()
            .map(|language| {
                Pattern::ALL
                    .iter()
                    .map(|&pattern| {
                        let source = language.pattern_source(pattern)?;
                        PatternQuery::new(*language, source).ok()
                    })
                    .collect()
            })
            .collect()
    });
    let position = LANGUAGES
        .iter()
        .position(|known| known.name() == language.name())?;
    all[position][pattern.index()].as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust, parse_source};

    #[test]
    fn every_query_compiles_and_follows_the_conventions() {
        for language in LANGUAGES {
            for pattern in Pattern::ALL {
                if let Some(source) = language.pattern_source(pattern) {
                    let compiled = PatternQuery::new(*language, source);
                    assert!(
                        compiled.is_ok(),
                        "{} {pattern:?}: {:?}",
                        language.name(),
                        compiled.err()
                    );
                }
            }
        }
    }

    fn check(source: &str) -> Result<PatternQuery, String> {
        PatternQuery::new(&Rust, source)
    }

    #[test]
    fn patterns_must_say_what_they_report() {
        assert!(check("(unsafe_block) @match").is_err());
        assert!(check("((unsafe_block) @match (#set! severity \"Warning\"))").is_err());
        assert!(
            check("((unsafe_block) @match (#set! severity \"Bad\") (#set! message \"m\"))")
                .is_err()
        );
        assert!(check("((unsafe_block) (#set! severity \"Info\") (#set! message \"m\"))").is_err());
        assert!(
            check(
                "((unsafe_block) @match (#oops! x) (#set! severity \"Info\") (#set! message \"m\"))"
            )
            .is_err()
        );
        assert!(
            check("((unsafe_block) @match (#set! severity \"Info\") (#set! message \"m\"))")
                .is_ok()
        );
        assert!(check("(const_item) @exclude").is_ok());
    }

    #[test]
    fn every_pattern_sits_at_its_index() {
        for (index, pattern) in Pattern::ALL.into_iter().enumerate() {
            assert_eq!(pattern.index(), index);
        }
    }

    fn whole(file: &ParsedFile) -> CodeRegion {
        (0..file.source().len()).into()
    }

    #[test]
    fn only_matches_starting_in_the_code_count() {
        let query = PatternQuery::new(&Rust, PANICS_OUTSIDE_CONSTS).unwrap();
        let code = "fn f() { panic!(\"a\"); fn g() { panic!(\"b\"); } panic!(\"c\"); }\n";
        let file = parse_source(&Rust, "a".into(), code.to_owned()).unwrap();
        let g = code.find("fn g").unwrap()..code.find(" panic!(\"c").unwrap();
        let outside_g = CodeRegion::new(0..code.len(), [g.clone()]);
        let keys = |region: &CodeRegion| -> Vec<String> {
            query
                .matches(&file, region)
                .into_iter()
                .map(|found| found.key)
                .collect()
        };
        assert_eq!(keys(&outside_g), ["panic!(\"a\")", "panic!(\"c\")"]);
        assert_eq!(keys(&g.into()), ["panic!(\"b\")"]);
    }

    fn keys(language: &'static dyn Language, query: &str, code: &str) -> Vec<String> {
        let query = PatternQuery::new(language, query).unwrap();
        let file = parse_source(language, "a".into(), code.to_owned()).unwrap();
        query
            .matches(&file, &whole(&file))
            .into_iter()
            .map(|found| found.key)
            .collect()
    }

    const PANICS_OUTSIDE_CONSTS: &str = r#"
        ((macro_invocation macro: (identifier) @_m (#eq? @_m "panic")) @match
          (#set! severity "Warning") (#set! message "panic"))
        ((identifier) @match (#eq? @match "late") (#set! severity "Info") (#set! message "late"))
        (const_item) @exclude
        (closure_expression) @include
    "#;

    #[test]
    fn matches_come_in_source_order_without_excluded_code() {
        let code = "fn f() { late; panic!(\"a\"); }\nconst C: () = panic!(\"c\");\nfn g() { panic!(\"b\"); }\n\
                    const L: fn() = || { panic!(\"d\") };\n";
        assert_eq!(
            keys(&Rust, PANICS_OUTSIDE_CONSTS, code),
            ["late", "panic!(\"a\")", "panic!(\"b\")", "panic!(\"d\")"]
        );
    }

    #[test]
    fn code_inside_excluded_code_has_no_matches() {
        let query = PatternQuery::new(&Rust, PANICS_OUTSIDE_CONSTS).unwrap();
        let code = "const F: fn() = { fn g() { panic!(\"x\") } g };\n";
        let file = parse_source(&Rust, "a".into(), code.to_owned()).unwrap();
        let g = code.find("fn g").unwrap()..code.find(" g }").unwrap();
        assert!(query.matches(&file, &g.into()).is_empty());
    }

    #[test]
    fn descendant_conditions_choose_the_code_an_exclude_pattern_marks() {
        let query = r#"
            ((macro_invocation macro: (identifier) @_m (#eq? @_m "panic")) @match
              (#set! severity "Warning") (#set! message "panic"))
            ((function_item) @exclude (#has-descendant? @exclude "identifier" "^quiet$"))
        "#;
        let code = "fn a() { quiet; panic!(\"a\"); fn inner() { panic!(\"i\"); } }\nfn b() { panic!(\"b\"); }\n";
        assert_eq!(keys(&Rust, query, code), ["panic!(\"b\")"]);
        let query = PatternQuery::new(&Rust, query).unwrap();
        let file = parse_source(&Rust, "a".into(), code.to_owned()).unwrap();
        let inner = code.find("fn inner").unwrap()..code.find(" }\nfn b").unwrap();
        assert!(query.matches(&file, &inner.into()).is_empty());
        let b = code.find("fn b").unwrap()..code.len();
        assert_eq!(query.matches(&file, &b.into()).len(), 1);
        let code = "fn c() { fn inner() { panic!(\"x\"); } }\n";
        let file = parse_source(&Rust, "a".into(), code.to_owned()).unwrap();
        let inner = code.find("fn inner").unwrap()..code.find(" }\n").unwrap();
        assert_eq!(query.matches(&file, &inner.into()).len(), 1);
    }

    #[test]
    fn descendant_conditions_choose_the_code_an_include_pattern_keeps() {
        let query = r#"
            ((macro_invocation macro: (identifier) @_m (#eq? @_m "panic")) @match
              (#set! severity "Warning") (#set! message "panic"))
            (static_item) @exclude
            ((closure_expression) @include (#has-descendant? @include "identifier" "^run$"))
        "#;
        let code =
            "static A: fn() = || { run; panic!(\"a\") };\nstatic B: fn() = || { panic!(\"b\") };\n";
        assert_eq!(keys(&Rust, query, code), ["panic!(\"a\")"]);
        let query = PatternQuery::new(&Rust, query).unwrap();
        let file = parse_source(&Rust, "a".into(), code.to_owned()).unwrap();
        let body = |name: &str| {
            let start = code.find(name).unwrap();
            let start = start + code[start..].find("{ ").unwrap() + 2;
            (start..start + code[start..].find(" }").unwrap()).into()
        };
        assert_eq!(query.matches(&file, &body("static A")).len(), 1);
        assert!(query.matches(&file, &body("static B")).is_empty());
    }

    #[test]
    fn key_captures_replace_the_matched_text() {
        let query = r#"
            ((function_item (function_modifiers) @key name: (identifier) @key) @match
              (#set! severity "Warning") (#set! message "unsafe fn"))
        "#;
        assert_eq!(keys(&Rust, query, "unsafe fn f() { 1 }"), ["unsafe f"]);
    }

    fn callees(language: &'static dyn Language, code: &str) -> Vec<Vec<String>> {
        let query = PatternQuery::new(
            language,
            r#"((call_expression function: (_) @callee) @match
                 (#set! severity "Info") (#set! message "call"))"#,
        )
        .unwrap();
        let file = parse_source(language, "a".into(), code.to_owned()).unwrap();
        query
            .matches(&file, &whole(&file))
            .into_iter()
            .map(|found| {
                found
                    .callee
                    .unwrap()
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn descendant_conditions_look_inside_the_whole_capture() {
        let query = r#"
            ((throw_statement) @match
              (#has-descendant? @match "string_literal" "(?i)stub")
              (#set! severity "Error") (#set! message "stub"))
        "#;
        let code = "void f() {\n  throw E(a + std::string(\"a STUB\"));\n  throw E(\"x\" /* stub */);\n  throw Stub{};\n}\n";
        let query = PatternQuery::new(&Cpp, query).unwrap();
        let file = parse_source(&Cpp, "a.cpp".into(), code.to_owned()).unwrap();
        let lines: Vec<usize> = query
            .matches(&file, &whole(&file))
            .iter()
            .map(|found| found.node.start_position().row + 1)
            .collect();
        assert_eq!(lines, [2]);
        assert!(PatternQuery::new(&Cpp, "((comment) @match (#has-descendant? @match \"comment\" \"(\") (#set! severity \"Info\") (#set! message \"m\"))").is_err());
    }

    #[test]
    fn callees_are_names_without_generic_arguments_or_comments() {
        assert_eq!(
            callees(&Rust, "fn f() { self.tx.send::<Vec<u8>>(); }"),
            [["self", "tx", "send"]]
        );
        assert_eq!(
            callees(&Rust, "fn f() { std::fs:: /* c */ remove_file(); }"),
            [["std", "fs", "remove_file"]]
        );
        assert_eq!(callees(&Cpp, "void f() { p->get<int>(); }"), [["p", "get"]]);
    }
}
