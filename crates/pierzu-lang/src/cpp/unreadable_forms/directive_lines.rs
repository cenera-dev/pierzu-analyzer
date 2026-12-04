//! Forms that stand on lines of their own between preprocessor directives.

use super::{Code, MOST_TOKENS_BACK};
use crate::cpp::lexer::{Lexer, Token, without_splices_at_end};
use std::borrow::Cow;
use std::ops::{Range, RangeInclusive};

/// The lines of a source, to find the line of a byte and read a preprocessor line.
struct Lines<'a> {
    source: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(source: &'a str) -> Self {
        let breaks = source.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            source,
            starts: std::iter::once(0).chain(breaks).collect(),
        }
    }

    fn of(&self, byte: usize) -> usize {
        self.starts.partition_point(|&start| start <= byte) - 1
    }

    /// The bytes of line `at` with its line end.
    fn range(&self, at: usize) -> Option<Range<usize>> {
        let start = *self.starts.get(at)?;
        let end = self
            .starts
            .get(at + 1)
            .copied()
            .unwrap_or(self.source.len());
        Some(start..end)
    }

    /// The bytes of line `at` without the line end and the space before it.
    fn code(&self, at: usize) -> Option<Range<usize>> {
        let range = self.range(at)?;
        let length = self.source[range.clone()].trim_end().len();
        Some(range.start..range.start + length)
    }

    /// The directive on line `at` without spaces and comments, or none when the line is not one or a comment stays open.
    fn directive(&self, at: usize) -> Option<String> {
        let mut text = self.source[self.range(at)?].trim();
        if !text.starts_with('#') {
            return None;
        }
        let mut code = String::new();
        loop {
            let line_comment = text.find("//");
            match text.find("/*") {
                Some(comment) if line_comment.is_none_or(|line| comment < line) => {
                    code.push_str(&text[..comment]);
                    let after = &text[comment + 2..];
                    text = &after[after.find("*/")? + 2..];
                }
                _ => break,
            }
        }
        code.push_str(text.split("//").next().unwrap_or_default());
        Some(code.split_whitespace().collect())
    }

    /// The directive on line `at`, when it does not go on to the next line.
    fn whole_directive(&self, at: usize) -> Option<String> {
        let code = self.code(at)?;
        if self.source[code].ends_with('\\') {
            return None;
        }
        self.directive(at)
    }

    fn is_directive(&self, at: usize, start: &str) -> bool {
        self.whole_directive(at)
            .is_some_and(|text| text.starts_with(start))
    }
}

impl Code<'_> {
    /// The forms around preprocessor branches; the namespaces only where one of the `errors` is.
    pub(super) fn directive_forms(&self, errors: &[Range<usize>]) -> Vec<Vec<Range<usize>>> {
        let lines = Lines::new(self.source);
        let mut forms = self.extern_c_guards(&lines);
        forms.extend(self.namespaces_opened_in_two_branches(&lines, errors));
        forms.extend(self.comments_inside_long_defines(errors));
        forms
    }

    /// The block comments on one line inside a `#define` of more than one line with one of the `errors`, before more of
    /// its text: the grammar ends the directive at such a comment and reads the rest of the macro as code. One form each.
    fn comments_inside_long_defines(&self, errors: &[Range<usize>]) -> Vec<Vec<Range<usize>>> {
        let has_error = |directive: &&Range<usize>| {
            errors
                .iter()
                .any(|error| error.start <= directive.end && error.end >= directive.start)
        };
        self.directives
            .iter()
            .filter(|directive| is_continued(&self.source[(*directive).clone()]))
            .filter(has_error)
            .flat_map(|directive| self.comments_before_more_text(directive.clone()))
            .collect()
    }

    /// Nothing after a comment on more than one line or a `//` comment, which the grammar does not read as one directive
    /// either; nothing in a directive other than `#define`.
    fn comments_before_more_text(&self, directive: Range<usize>) -> Vec<Vec<Range<usize>>> {
        let Some((name, body_start, mut lexer)) = self.read_directive(&directive) else {
            return Vec::new();
        };
        if name != "define" {
            return Vec::new();
        }
        let body = &self.source[body_start..directive.end];
        let (mut comments, mut before_more_text) = (Vec::new(), Vec::new());
        loop {
            let start = lexer.position();
            let Some(token) = lexer.next() else {
                return before_more_text;
            };
            let text = without_splices_at_end(&body[start..lexer.position()]);
            if token != Token::Space {
                before_more_text.append(&mut comments);
            } else if text.starts_with("//") || (text.starts_with("/*") && text.contains('\n')) {
                return before_more_text;
            } else if text.starts_with("/*") {
                let comment = body_start + start..body_start + start + text.len();
                comments.push(vec![comment]);
            }
        }
    }

    /// The name of a directive (`define`), the byte where its text starts, and a lexer of that text after the name.
    fn read_directive(&self, directive: &Range<usize>) -> Option<(Cow<'_, str>, usize, Lexer<'_>)> {
        let marker = if self.source[directive.start..].starts_with('#') {
            1
        } else {
            2
        };
        let body_start = directive.start + marker;
        let mut lexer = Lexer::new(&self.source[body_start..directive.end]);
        let Some(Token::Identifier(name)) = lexer.find(|token| *token != Token::Space) else {
            return None;
        };
        Some((lexer.word(&name), body_start, lexer))
    }

    /// From `#` to the end of the name, without a comment after it.
    pub(super) fn undef_name(&self, directive: &Range<usize>) -> Option<Range<usize>> {
        let (name, body_start, mut lexer) = self.read_directive(directive)?;
        if name != "undef" {
            return None;
        }
        let Some(Token::Identifier(undefined)) = lexer.find(|token| *token != Token::Space) else {
            return None;
        };
        Some(directive.start..body_start + undefined.end)
    }

    /// The guard of a C header, whose `extern "C" {` and `}` stand in two `#ifdef __cplusplus` blocks, which the grammar
    /// reads as a block that never ends: both lines as one form, where the braces between them balance, the innermost
    /// first. The braces are tokens, so a brace in a comment or a string is none; the directive lines are read as text.
    fn extern_c_guards(&self, lines: &Lines) -> Vec<Vec<Range<usize>>> {
        let is_guarded = |first: usize, last: usize| self.is_guarded_line(lines, first, last);
        let mut open: Vec<Option<Range<usize>>> = Vec::new();
        let mut guards = Vec::new();
        for at in 0..self.tokens.len() {
            if self.is(at, '{') {
                let opener = self
                    .extern_c_opener(at)
                    .filter(|tokens| is_guarded(*tokens.start(), *tokens.end()));
                open.push(opener.map(|tokens| self.span(tokens)));
            } else if self.is(at, '}')
                && let Some(opener) = open.pop()
                && let Some(opener) = opener.filter(|_| is_guarded(at, at))
            {
                guards.push(vec![opener, self.span(at..=at)]);
            }
        }
        guards
    }

    /// `#if` `namespace a {` `#else` `namespace b {` `#endif`, each on a line of its own, with one `}` for both: the
    /// grammar reads the first branch only when the directives and the second opener are blank. Not after `#if 0`, whose
    /// first branch is never compiled.
    fn namespaces_opened_in_two_branches(
        &self,
        lines: &Lines,
        errors: &[Range<usize>],
    ) -> Vec<Vec<Range<usize>>> {
        let last_error_end = errors
            .iter()
            .map(|error| error.end)
            .max()
            .unwrap_or_default();
        let pairs: Vec<(RangeInclusive<usize>, Vec<Range<usize>>)> = (0..self.tokens.len())
            .filter_map(|brace| self.namespace_opener(lines, brace))
            .filter_map(|second| {
                let line = self.line_of(lines, *second.start());
                let if_line = line.checked_sub(3)?;
                // The `#else` line, a token of its own, stands between the two openers.
                let first = self.namespace_opener(lines, second.start().checked_sub(2)?)?;
                let opens_branches = lines.whole_directive(if_line).is_some_and(|text| {
                    text.starts_with("#if") && !matches!(text.as_str(), "#if0" | "#iffalse")
                });
                let is_pair = self.line_of(lines, *first.start()) == if_line + 1
                    && opens_branches
                    && lines.is_directive(line - 1, "#else")
                    && lines.is_directive(line + 1, "#endif");
                let parts = [
                    lines.code(if_line)?,
                    lines.code(line - 1)?,
                    self.span(second.clone()),
                    lines.code(line + 1)?,
                ];
                is_pair.then(|| (second, parts.to_vec()))
            })
            .collect();
        let skipped: Vec<usize> = pairs.iter().map(|(second, _)| *second.end()).collect();
        let near_error = |parts: &Vec<Range<usize>>| parts[0].start < last_error_end;
        if !pairs.iter().any(|(_, parts)| near_error(parts)) || !self.braces_pair_without(&skipped)
        {
            return Vec::new();
        }
        pairs
            .into_iter()
            .map(|(_, parts)| parts)
            .filter(near_error)
            .collect()
    }

    /// Every brace of the file has its pair when the braces at `skipped` (in order) are none.
    fn braces_pair_without(&self, skipped: &[usize]) -> bool {
        let mut depth = 0usize;
        for at in (0..self.tokens.len()).filter(|at| skipped.binary_search(at).is_err()) {
            if self.is(at, '{') {
                depth += 1;
            } else if self.is(at, '}') {
                let Some(outer) = depth.checked_sub(1) else {
                    return false;
                };
                depth = outer;
            }
        }
        depth == 0
    }

    /// `namespace a::b {` ending at the brace at `brace`, alone on its line and with no other brace or `;`: its tokens.
    fn namespace_opener(&self, lines: &Lines, brace: usize) -> Option<RangeInclusive<usize>> {
        if !self.is(brace, '{') {
            return None;
        }
        let line = self.line_of(lines, brace);
        let start = (0..=brace)
            .rev()
            .take(MOST_TOKENS_BACK)
            .take_while(|&token| self.line_of(lines, token) == line)
            .last()?;
        let opens_one = !(start..brace).any(|token| self.is_any(token, &['{', '}', ';']));
        let is_opener = self.is_word(start, &["namespace"])
            && opens_one
            && self.stands_alone(lines, start, brace);
        is_opener.then_some(start..=brace)
    }

    fn line_of(&self, lines: &Lines, token: usize) -> usize {
        lines.of(self.tokens[token].1.start)
    }

    /// No other token stands on the lines of the tokens from `first` to `last`.
    fn stands_alone(&self, lines: &Lines, first: usize, last: usize) -> bool {
        let before = first
            .checked_sub(1)
            .is_none_or(|at| self.line_of(lines, at) < self.line_of(lines, first));
        let after = self
            .tokens
            .get(last + 1)
            .is_none_or(|_| self.line_of(lines, last + 1) > lines.of(self.tokens[last].1.end));
        before && after
    }

    /// The tokens from `first` to `last` are a line of their own between `#ifdef __cplusplus` and `#endif`.
    fn is_guarded_line(&self, lines: &Lines, first: usize, last: usize) -> bool {
        let line = self.line_of(lines, first);
        let directive = |at: Option<usize>| at.and_then(|at| lines.directive(at));
        let opens = directive(line.checked_sub(1)).is_some_and(|text| {
            matches!(
                text.as_str(),
                "#ifdef__cplusplus" | "#ifdefined(__cplusplus)" | "#ifdefined__cplusplus"
            )
        });
        let closes = directive(Some(line + 1)).is_some_and(|text| text.starts_with("#endif"));
        let ends_line = lines.of(self.tokens[last].1.end) == line;
        opens && closes && ends_line && self.stands_alone(lines, first, last)
    }

    /// `extern "C" {` ending at the brace at `brace`: its tokens.
    fn extern_c_opener(&self, brace: usize) -> Option<RangeInclusive<usize>> {
        let start = brace.checked_sub(2)?;
        let is_c = matches!(self.tokens[start + 1].0, Token::Other)
            && &self.source[self.tokens[start + 1].1.clone()] == "\"C\"";
        (self.is_word(start, &["extern"]) && is_c).then_some(start..=brace)
    }
}

fn is_continued(directive: &str) -> bool {
    directive.contains("\\\n") || directive.contains("\\\r\n")
}
