//! Valid code that the grammar cannot read, but reads right when a part of it is blank space.

use super::lexer::{Lexer, Token, without_splices_at_end};
use pierzu_core::ParsedFile;
use std::ops::Range;

/// What to read as blank space, form by form: only in statements with an error.
pub(super) fn unreadable_forms(file: &ParsedFile) -> Vec<Vec<Range<usize>>> {
    let source = file.source();
    let code = Code::new(source);
    let mut errors = file
        .unaccepted_errors(file.tree().root_node())
        .map(|error| error.byte_range())
        .collect::<Vec<_>>();
    errors.sort_by_key(|error| error.start);
    let mut forms = if errors.is_empty() {
        Vec::new()
    } else {
        code.extern_c_guards()
    };
    let mut errors = errors.into_iter().peekable();
    let mut reach = 0;
    for statement in code.statements() {
        let bytes = code.bytes(&statement);
        let mut has_error = reach > bytes.start;
        while let Some(error) = errors.next_if(|error| error.start <= bytes.end) {
            has_error |= error.end >= bytes.start;
            reach = reach.max(error.end);
        }
        if has_error {
            forms.extend(code.forms_in(statement));
        }
    }
    forms
}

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

    /// The directive on line `at` without spaces and comments, or none when the line is not one or a comment stays open.
    fn directive(&self, at: usize) -> Option<String> {
        let start = *self.starts.get(at)?;
        let end = self
            .starts
            .get(at + 1)
            .copied()
            .unwrap_or(self.source.len());
        let mut text = self.source[start..end].trim();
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
}

/// Words that can stand before the `::` of `::S`, and are no part of its name.
const BEFORE_GLOBAL_NAMES: &[&str] = &[
    "__int16",
    "__int32",
    "__int64",
    "__int8",
    "__wchar_t",
    "auto",
    "bool",
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "double",
    "extern",
    "float",
    "inline",
    "int",
    "long",
    "mutable",
    "register",
    "return",
    "short",
    "signed",
    "static",
    "thread_local",
    "throw",
    "typedef",
    "typename",
    "unsigned",
    "using",
    "void",
    "volatile",
    "wchar_t",
];

/// How far back a parameter or the template arguments of a class can start.
const MOST_TOKENS_BACK: usize = 200;

/// How long an attribute can be.
const MOST_ATTRIBUTE_TOKENS: usize = 200;

const NEVER_BEFORE_PARAMETERS: &[&str] = &[
    "catch",
    "for",
    "if",
    "constexpr",
    "return",
    "switch",
    "while",
];

enum Step {
    /// The first token of what was stepped over.
    Over(usize),
    /// The bracket around everything up to here.
    Out(usize),
}

struct Code<'a> {
    source: &'a str,
    tokens: Vec<(Token, Range<usize>)>,
}

impl<'a> Code<'a> {
    fn new(source: &'a str) -> Self {
        let mut lexer = Lexer::new(source);
        let mut tokens = Vec::new();
        loop {
            let start = lexer.position();
            let Some(token) = lexer.next() else {
                break;
            };
            if token != Token::Space {
                tokens.push((token, start..lexer.position()));
            }
        }
        Self { source, tokens }
    }

    /// The tokens between `;` and braces; the braces of a default argument do not end its statement.
    fn statements(&self) -> impl Iterator<Item = Range<usize>> {
        let ends = (0..self.tokens.len()).filter(|&at| self.ends_statement(at));
        let mut start = 0;
        ends.chain([self.tokens.len()]).map(move |end| {
            let statement = start..end;
            start = end + 1;
            statement
        })
    }

    fn ends_statement(&self, at: usize) -> bool {
        match self.tokens[at].0 {
            Token::EndOfBranch | Token::Punctuation(';') => true,
            Token::Punctuation('{') => !self.is_empty_default(at.wrapping_sub(1)),
            Token::Punctuation('}') => !self.is_empty_default(at.wrapping_sub(2)),
            _ => false,
        }
    }

    fn bytes(&self, tokens: &Range<usize>) -> Range<usize> {
        let end = self
            .tokens
            .get(tokens.end)
            .map_or(self.source.len(), |(_, bytes)| bytes.end);
        let start = match tokens.start.checked_sub(1) {
            Some(before) => self.tokens[before].1.end,
            None => 0,
        };
        start..end
    }

    fn forms_in(&self, statement: Range<usize>) -> Vec<Vec<Range<usize>>> {
        let instantiation = self.extern_of_instantiation(&statement);
        statement
            .clone()
            .filter_map(|at| self.form_at(at, statement.start))
            .chain(instantiation)
            .filter_map(|tokens| self.parts(tokens))
            .collect()
    }

    /// The `extern` of `extern template class S<int>;`, which the grammar reads only without it.
    fn extern_of_instantiation(&self, statement: &Range<usize>) -> Option<Range<usize>> {
        let at = statement.start;
        let is_instantiation = statement.len() >= 2
            && self.is_word(at, &["extern"])
            && self.is_word(at + 1, &["template"])
            && self.is(statement.end, ';');
        is_instantiation.then_some(at..at + 1)
    }

    /// The tokens of the form at `at`; the comments between them are no part of it.
    fn form_at(&self, at: usize, first: usize) -> Option<Range<usize>> {
        if self.are(at, ['[', '[']) && self.follows_enum_key(at, first) {
            return Some(at..self.end_of_attribute(at)? + 1);
        }
        if self.are(at, [':', ':', '*']) && self.touch(at) {
            let start = self.start_of_qualifier(at, first)?;
            return (!self.is_in_conversion(start, first)).then_some(start..at + 2);
        }
        if self.is_arrow_star(at) {
            return Some(at + 2..at + 3);
        }
        self.is_empty_default(at).then_some(at..at + 3)
    }

    /// The guard of a C header, whose `extern "C" {` and `}` stand in two `#ifdef __cplusplus` blocks, which the grammar
    /// reads as a block that never ends: both lines as one form, where the braces between them balance, the innermost
    /// first. The braces are tokens, so a brace in a comment or a string is none; the directive lines are read as text.
    fn extern_c_guards(&self) -> Vec<Vec<Range<usize>>> {
        let lines = Lines::new(self.source);
        let is_guarded = |first: usize, last: usize| self.is_guarded_line(&lines, first, last);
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

    /// The tokens from `first` to `last` are a line of their own between `#ifdef __cplusplus` and `#endif`.
    fn is_guarded_line(&self, lines: &Lines, first: usize, last: usize) -> bool {
        let line_of = |token: usize| lines.of(self.tokens[token].1.start);
        let line = line_of(first);
        let directive = |at: Option<usize>| at.and_then(|at| lines.directive(at));
        let opens = directive(line.checked_sub(1)).is_some_and(|text| {
            matches!(
                text.as_str(),
                "#ifdef__cplusplus" | "#ifdefined(__cplusplus)" | "#ifdefined__cplusplus"
            )
        });
        let closes = directive(Some(line + 1)).is_some_and(|text| text.starts_with("#endif"));
        let ends_line = lines.of(self.tokens[last].1.end) == line;
        let before = first.checked_sub(1).is_none_or(|at| line_of(at) < line);
        let after = self
            .tokens
            .get(last + 1)
            .is_none_or(|_| line_of(last + 1) > line);
        opens && closes && ends_line && before && after
    }

    /// `extern "C" {` ending at the brace at `brace`: its tokens.
    fn extern_c_opener(&self, brace: usize) -> Option<std::ops::RangeInclusive<usize>> {
        let start = brace.checked_sub(2)?;
        let is_c = matches!(self.tokens[start + 1].0, Token::Other)
            && &self.source[self.tokens[start + 1].1.clone()] == "\"C\"";
        (self.is_word(start, &["extern"]) && is_c).then_some(start..=brace)
    }

    /// The bytes from the first to the last of `tokens`.
    fn span(&self, tokens: std::ops::RangeInclusive<usize>) -> Range<usize> {
        self.tokens[*tokens.start()].1.start..self.tokens[*tokens.end()].1.end
    }

    /// `enum`, `enum class` or `enum struct` just before, where the grammar takes no attribute.
    fn follows_enum_key(&self, at: usize, first: usize) -> bool {
        let before = |back: usize| at.checked_sub(back).filter(|&token| token >= first);
        let is_word = |back: usize, words: &[&str]| {
            before(back).is_some_and(|token| self.is_word(token, words))
        };
        is_word(1, &["enum"]) || (is_word(1, &["class", "struct"]) && is_word(2, &["enum"]))
    }

    /// The second `]` of the `]]` that closes the attribute opened at `at`; none past a statement or far away.
    fn end_of_attribute(&self, at: usize) -> Option<usize> {
        let mut depth = 0usize;
        let last = self.tokens.len().min(at + MOST_ATTRIBUTE_TOKENS);
        for token in at + 2..last {
            if depth == 0 && self.is_any(token, &[';', '{', '}']) {
                return None;
            }
            if self.is(token, '[') {
                depth += 1;
            } else if self.is(token, ']') {
                if depth == 0 {
                    return self.is(token + 1, ']').then_some(token + 1);
                }
                depth -= 1;
            }
        }
        None
    }

    /// `None` when a line ends inside a token.
    fn parts(&self, tokens: Range<usize>) -> Option<Vec<Range<usize>>> {
        self.tokens[tokens]
            .iter()
            .map(|(_, bytes)| {
                let text = without_splices_at_end(&self.source[bytes.clone()]);
                (!text.contains('\n')).then_some(bytes.start..bytes.start + text.len())
            })
            .collect()
    }

    fn is_arrow_star(&self, at: usize) -> bool {
        self.are(at, ['-', '>', '*'])
            && self.touch(at)
            && self.touch(at + 1)
            && !self.follows_touching_minus(at)
            && !at
                .checked_sub(1)
                .is_some_and(|before| self.is_word(before, &["operator"]))
            && !self.is_any(at + 3, &['(', '*', '&'])
    }

    /// The type of `operator int S::*()`, which is part of the name.
    fn is_in_conversion(&self, start: usize, first: usize) -> bool {
        let names_type = |at: usize| self.is(at, ':') || self.is_name(at);
        (first..start)
            .rev()
            .take(MOST_TOKENS_BACK)
            .any(|at| self.is_word(at, &["operator"]) && names_type(at + 1))
    }

    /// `= {}` at the end of a parameter.
    fn is_empty_default(&self, at: usize) -> bool {
        self.are(at, ['=', '{', '}']) && self.is_any(at + 3, &[',', ')']) && self.ends_parameter(at)
    }

    fn ends_parameter(&self, end: usize) -> bool {
        let Some(open) = self.open_parenthesis_before(end) else {
            return false;
        };
        let last = end - 1;
        let is_part_of_operator =
            matches!(self.tokens[last].0, Token::Punctuation(_)) && self.touch(last);
        !is_part_of_operator && self.can_open_parameters(open) && self.is_declaration(open + 1, end)
    }

    /// The `(` that is still open at `end`.
    fn open_parenthesis_before(&self, end: usize) -> Option<usize> {
        let mut at = end;
        for _ in 0..MOST_TOKENS_BACK {
            match self.step_back(at)? {
                Step::Over(before) if self.is(before, ';') => return None,
                Step::Over(before) => at = before,
                Step::Out(open) => return self.is(open, '(').then_some(open),
            }
        }
        None
    }

    /// From `end` to the token before it, or to the start of the group in brackets that ends there.
    fn step_back(&self, end: usize) -> Option<Step> {
        let last = end.checked_sub(1)?;
        if self.is_any(last, &['(', '{']) {
            return Some(Step::Out(last));
        }
        let mut depth = 0;
        for at in (0..end).rev().take(MOST_TOKENS_BACK) {
            depth += i32::from(self.is_any(at, &[')', '}']));
            depth -= i32::from(self.is_any(at, &['(', '{']));
            if depth == 0 {
                return Some(Step::Over(at));
            }
        }
        None
    }

    /// Whether the last of the parameters from `start` to `end` is written as a type and, perhaps, a name.
    fn is_declaration(&self, start: usize, end: usize) -> bool {
        let comma = (start..end).rev().find(|&at| self.is(at, ','));
        let start = comma.map_or(start, |comma| comma + 1);
        let starts_type = self.is_name(start) || self.are(start, [':', ':']);
        let holds_expression = (start..end).any(|at| self.is_any(at, &['.', '[', '-']));
        let has_type_before_name = (start + 1..end).any(|at| {
            self.is_name(at) && self.is_name(at - 1) || self.is_any(at, &['*', '&', '>'])
        });
        starts_type
            && has_type_before_name
            && !self.is_word(start, &["return"])
            && !holds_expression
    }

    /// The `(` at `at`, after a name, an operator or the captures of a lambda.
    fn can_open_parameters(&self, at: usize) -> bool {
        at.checked_sub(1).is_some_and(|before| {
            matches!(
                self.tokens[before].0,
                Token::Identifier(_) | Token::Punctuation(_)
            ) && !self.is_word(before, NEVER_BEFORE_PARAMETERS)
        })
    }

    /// Where the name before the `::` at `colons` starts, with its own qualifiers and template arguments.
    fn start_of_qualifier(&self, colons: usize, first: usize) -> Option<usize> {
        let mut start = self.start_of_name(colons, first)?;
        loop {
            let word = start.checked_sub(1).filter(|&word| word >= first);
            if word.is_some_and(|word| self.is_word(word, &["template"])) {
                start -= 1;
            }
            let before = start.checked_sub(2).filter(|&before| before >= first);
            let Some(before) = before.filter(|&before| self.are(before, [':', ':'])) else {
                return Some(start);
            };
            match self.start_of_name(before, first) {
                Some(name) => start = name,
                None => return Some(before),
            }
        }
    }

    /// Of the name that ends before `end`.
    fn start_of_name(&self, end: usize, first: usize) -> Option<usize> {
        let mut last = end.checked_sub(1)?;
        if self.is(last, '>') {
            last = self
                .start_of_template_arguments(last, first)?
                .checked_sub(1)?;
        }
        let is_name =
            last >= first && self.is_name(last) && !self.is_word(last, BEFORE_GLOBAL_NAMES);
        is_name.then_some(last)
    }

    fn start_of_template_arguments(&self, end: usize, first: usize) -> Option<usize> {
        let mut open = 0;
        let mut before = end + 1;
        for _ in 0..MOST_TOKENS_BACK {
            let Step::Over(at) = self.step_back(before)? else {
                return None;
            };
            if at < first {
                return None;
            }
            before = at;
            let is_comparison = self.touch(at) && self.is(at + 1, '=');
            if !is_comparison && !self.follows_touching_minus(at) {
                open += i32::from(self.is(at, '>'));
                open -= i32::from(self.is(at, '<'));
            }
            if open == 0 {
                return Some(at);
            }
        }
        None
    }

    fn follows_touching_minus(&self, at: usize) -> bool {
        at.checked_sub(1)
            .is_some_and(|before| self.is(before, '-') && self.touch(before))
    }

    /// Whether nothing stands between the token at `at` and the next one.
    fn touch(&self, at: usize) -> bool {
        self.tokens
            .get(at + 1)
            .is_some_and(|(_, next)| self.tokens[at].1.end == next.start)
    }

    fn is_name(&self, at: usize) -> bool {
        matches!(self.tokens[at].0, Token::Identifier(_))
    }

    fn is_word(&self, at: usize, words: &[&str]) -> bool {
        match &self.tokens[at].0 {
            Token::Identifier(word) => words.contains(&&self.source[word.clone()]),
            _ => false,
        }
    }

    fn is(&self, at: usize, punctuation: char) -> bool {
        self.tokens
            .get(at)
            .is_some_and(|(token, _)| *token == Token::Punctuation(punctuation))
    }

    fn is_any(&self, at: usize, marks: &[char]) -> bool {
        marks.iter().any(|&mark| self.is(at, mark))
    }

    fn are<const N: usize>(&self, at: usize, marks: [char; N]) -> bool {
        marks
            .into_iter()
            .enumerate()
            .all(|(next, mark)| at.checked_add(next).is_some_and(|at| self.is(at, mark)))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Cpp, Language, parse_source};
    use pierzu_core::ParsedFile;
    use std::time::{Duration, Instant};

    fn parse(source: &str) -> ParsedFile {
        parse_source(&Cpp, "a.cpp".into(), source.to_owned()).unwrap()
    }

    /// `blanked` marks with `_` what is read as blank space.
    #[track_caller]
    fn assert_read(source: &str, blanked: &str) {
        let file = parse(source);
        assert!(!file.has_parse_errors(), "{source}");
        let expected: String = source
            .chars()
            .zip(blanked.chars())
            .map(|(written, mark)| {
                if mark == '_' && written != '_' {
                    ' '
                } else {
                    mark
                }
            })
            .collect();
        assert_eq!(file.source(), expected, "{source}");
        assert_eq!(source.len(), blanked.len(), "{source}");
    }

    #[test]
    fn pointers_to_members_are_read() {
        for (source, blanked) in [
            ("using P = int S::*;", "using P = int ___*;"),
            ("using P = int n::Q::*;", "using P = int ______*;"),
            ("using P = int ::S::*;", "using P = int _____*;"),
            (
                "using P = const ::S* ::S::*;",
                "using P = const ::S* _____*;",
            ),
            (
                "using P = int V<int> ::S::*;",
                "using P = int ____________*;",
            ),
            ("using P = int V<int>::*;", "using P = int ________*;"),
            ("using P = int V<V<int>>::*;", "using P = int ___________*;"),
            ("using P = int n::W<int>::*;", "using P = int ___________*;"),
            (
                "int (S::*g(int))() = delete;",
                "int (___*g(int))() = delete;",
            ),
            (
                "using P = int T::template X<int>::*;",
                "using P = int ____________________*;",
            ),
            (
                "using B = W<int V<(3 > 2)>::*>;",
                "using B = W<int ____________*>;",
            ),
            (
                "using B = W<int V<decltype(q->x)>::*>;",
                "using B = W<int ___________________*>;",
            ),
            (
                "using B = W<int V<q->x>::*>;",
                "using B = W<int _________*>;",
            ),
            ("using P = __int64 ::S::*;", "using P = __int64 _____*;"),
            (
                "using P = V<int W<(3 >= 1)>::*>;",
                "using P = V<int _____________*>;",
            ),
            (
                "using P = V<int W<3 >= 1>::*>;",
                "using P = V<int ___________*>;",
            ),
            ("using P = int (S::*)(int);", "using P = int (___*)(int);"),
            ("typedef int (S::*P)(int);", "typedef int (___*P)(int);"),
            ("V<int S::*> v;", "V<int ___*> v;"),
            ("V<int (S::*)(int)> v;", "V<int (___*)(int)> v;"),
            ("struct Z { int S::*p; };", "struct Z { int ___*p; };"),
            (
                "template<class R, class C> struct K<R C::*> {};",
                "template<class R, class C> struct K<R ___*> {};",
            ),
            (
                "template<class R, class C, class... A> struct K<R (C::*)(A...) const> {};",
                "template<class R, class C, class... A> struct K<R (___*)(A...) const> {};",
            ),
            (
                "int f(int S::*) { return 0; }",
                "int f(int ___*) { return 0; }",
            ),
            (
                "auto f() { return (int (S::*)(int))&S::g; }",
                "auto f() { return (int (___*)(int))&S::g; }",
            ),
            (
                "struct Z { int S::*p = {}; int (S::*q)(int) = {}; };",
                "struct Z { int ___*p = {}; int (___*q)(int) = {}; };",
            ),
            (
                "struct Z { int operator->*(int S::*) { return 0; } };",
                "struct Z { int operator->*(int ___*) { return 0; } };",
            ),
            ("int f() { return s->*p; }", "int f() { return s->_p; }"),
            (
                "int f() { return (s->*p)(1); }",
                "int f() { return (s->_p)(1); }",
            ),
            ("int f() { s->*p = 3; }", "int f() { s->_p = 3; }"),
        ] {
            assert_read(source, blanked);
        }
    }

    #[test]
    fn a_member_function_pointer_type_in_a_static_assert_is_read() {
        let source = "#include <type_traits>\nstruct T { int f(long) { return 1; } };\n\
                      static_assert(std::is_same_v<decltype(&T::f), int (T::*)(long)>);";
        assert_read(source, &source.replace("(T::*)", "(___*)"));
    }

    #[test]
    fn a_cast_to_a_pointer_to_member_is_read() {
        let file = parse("auto f() { return static_cast<int (S::*)(int)>(&S::g); }");
        assert!(!file.has_parse_errors());
    }

    #[test]
    fn functions_that_look_like_a_comparison_are_read() {
        for (source, blanked) in [
            (
                "int f(S* a = {}) { return 0; }",
                "int f(S* a ____) { return 0; }",
            ),
            (
                "int f(S&& a = {}) { return 0; }",
                "int f(S&& a ____) { return 0; }",
            ),
            (
                "int f(::S* a = {}) { return 0; }",
                "int f(::S* a ____) { return 0; }",
            ),
            (
                "int f(__int64* a = {}) { return 0; }",
                "int f(__int64* a ____) { return 0; }",
            ),
            (
                "int f(S* a = { }) { return 0; }",
                "int f(S* a _____) { return 0; }",
            ),
            (
                "int f(S* a = {}, S* b = {}) { return 0; }",
                "int f(S* a ____, S* b ____) { return 0; }",
            ),
            (
                "int f(std::span<S* const> a = {}) { return 0; }",
                "int f(std::span<S* const> a ____) { return 0; }",
            ),
        ] {
            assert_read(source, blanked);
            let functions = Cpp.function_units(&parse(source));
            assert_eq!(functions.len(), 1, "{source}");
        }
    }

    #[test]
    fn an_attribute_on_an_enum_is_read() {
        for (source, blanked) in [
            (
                "enum class [[nodiscard]] Result : std::uint8_t { a, b };",
                "enum class _____________ Result : std::uint8_t { a, b };",
            ),
            (
                "enum [[deprecated(\"x\")]] E { a };",
                "enum ___________________ E { a };",
            ),
            (
                "enum struct [[nodiscard, deprecated]] F { a };",
                "enum struct _________________________ F { a };",
            ),
        ] {
            assert_read(source, blanked);
        }
        let attribute_elsewhere = "class [[nodiscard]] Expected {};\nint a[[] { return 1; }()];";
        assert_eq!(parse(attribute_elsewhere).source(), attribute_elsewhere);
    }

    #[test]
    fn an_explicit_instantiation_declaration_is_read() {
        for source in [
            "template <class A> class H {};\nextern template class H<int>;\nint g() { return 2; }",
            "namespace n { template <class A> struct H {}; }\nextern template struct n::H<char>;\nint g() { return 2; }",
            "template <class A> int f(A) { return 1; }\nextern template int f<int>(int);\nint g() { return 2; }",
            "template <class A> class H {};\nextern template class H<int>;\nextern template class H<char>;\nint g() { return 2; }",
            "namespace m { template <class A> class H {}; extern template class H<int>; }\nint g() { return 2; }",
        ] {
            assert_read(source, &source.replace("extern", "______"));
            let functions = Cpp.function_units(&parse(source));
            let last = functions.last().map(|unit| unit.node_bytes.start);
            assert_eq!(last, source.find("int g"), "{source}");
        }
    }

    #[test]
    fn an_extern_that_is_no_instantiation_stays() {
        let source = "struct S {};\ntemplate <class T> struct V {};\nextern int V<int S::*>::*q;";
        let blanked = "struct S {};\ntemplate <class T> struct V {};\nextern int _____________*q;";
        assert_read(source, blanked);
    }

    #[test]
    fn the_guard_of_a_c_header_is_read() {
        let source = "#ifdef __cplusplus\nextern \"C\" {  // C names\n#endif\nint f(void);\n\
                      #ifdef __cplusplus\n}\n#endif\n";
        let blanked = "#ifdef __cplusplus\n____________  // C names\n#endif\nint f(void);\n\
                       #ifdef __cplusplus\n_\n#endif\n";
        assert_read(source, blanked);
        let nested = "#if defined(__cplusplus)\nextern \"C\" {\n#endif\nstruct S { int a; };\n\
                      #ifdef __cplusplus\n}\n#endif\n";
        let blanked = "#if defined(__cplusplus)\n____________\n#endif\nstruct S { int a; };\n\
                       #ifdef __cplusplus\n_\n#endif\n";
        assert_read(nested, blanked);
        let plain = "extern \"C\" {\nint f(void);\n}\n";
        assert_read(plain, plain);
    }

    #[test]
    fn a_guard_leaves_the_forms_inside_it_and_pairs_its_own_brace() {
        let around = "#ifdef __cplusplus\nextern \"C\" {\n#endif\nint f(S* a = {}) { return 0; }\n\
                      #ifdef __cplusplus\n}  /* extern C */\n#endif\n";
        let blanked = "#ifdef __cplusplus\n____________\n#endif\nint f(S* a ____) { return 0; }\n\
                       #ifdef __cplusplus\n_  /* extern C */\n#endif\n";
        assert_read(around, blanked);
        let nested = format!("{around}{around}");
        assert_read(&nested, &format!("{blanked}{blanked}"));
    }

    #[test]
    fn many_guards_on_one_line_are_read_in_reasonable_time() {
        let source = format!("{}int f(;\n", "extern \"C\" { } ".repeat(20_000));
        let start = Instant::now();
        let _ = parse(&source);
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        let commented = "#ifdef __cplusplus\nextern \"C\" {\n#endif // a /* note\nint f(void);\n\
                         #ifdef __cplusplus\n}\n#endif\n";
        let blanked = "#ifdef __cplusplus\n____________\n#endif // a /* note\nint f(void);\n\
                       #ifdef __cplusplus\n_\n#endif\n";
        assert_read(commented, blanked);
    }

    #[test]
    fn a_guard_in_a_comment_or_another_block_is_none() {
        let commented = "#ifdef __cplusplus\nextern \"C\" {\n#endif\nint f(void);\n/* usage:\n#ifdef __cplusplus\n}\n\
                         #endif\n*/\n#ifdef __cplusplus\n}\n#endif\n";
        let blanked = "#ifdef __cplusplus\n____________\n#endif\nint f(void);\n/* usage:\n#ifdef __cplusplus\n}\n\
                       #endif\n*/\n#ifdef __cplusplus\n_\n#endif\n";
        assert_read(commented, blanked);
        let namespace = "namespace wrap {\n#ifdef __cplusplus\nextern \"C\" {\n#endif\nint f(void);\n}\n\
                         #ifdef __cplusplus\n}\n#endif\n";
        assert_eq!(parse(namespace).source(), namespace);
    }

    #[test]
    fn what_the_grammar_can_read_stays_as_it_is() {
        for source in [
            "int f(int S::*p) { return s.*p; }",
            "int f() { return k::c * b1 + x->y * z; }",
            "struct Y { static int s(); }; int f() { return Y::s() * 2; }",
            "int f(V<int> a = {}) { return 0; }",
            "int x = {};",
            "// int S::*;\nconst char* s = \"int S::* s->*p = {}\";",
            "#define P(x) int (S::*)(x)\nint x;",
        ] {
            assert_read(source, source);
        }
    }

    #[test]
    fn statements_without_an_error_stay_as_they_are() {
        for (source, blanked) in [
            (
                "int f(int S::*p) { return 0; }\nusing P = int S::*;\n",
                "int f(int S::*p) { return 0; }\nusing P = int ___*;\n",
            ),
            (
                "int f() { int S::*p = q; return s->*p; }",
                "int f() { int S::*p = q; return s->_p; }",
            ),
            (
                "int g(V<int> a = {}) { return 0; }\nint f(S* a = {}) { return 0; }",
                "int g(V<int> a = {}) { return 0; }\nint f(S* a ____) { return 0; }",
            ),
        ] {
            assert_read(source, blanked);
        }
    }

    #[test]
    fn comments_lines_and_directives_inside_a_form_stay() {
        for (source, blanked) in [
            (
                "using P = int (very::longer::\n    Klass::*)(int);\nint f() { return 1; }",
                "using P = int (______________\n    _______*)(int);\nint f() { return 1; }",
            ),
            (
                "int f(S* a = {\n}, int b = 1) { return 1; }",
                "int f(S* a _ _\n_, int b = 1) { return 1; }",
            ),
            ("using P = int S::\\\n*;", "using P = int ___\\\n*;"),
            (
                "using P = int n:: /* TODO: x */ Q::*;",
                "using P = int ___ /* TODO: x */ ___*;",
            ),
            (
                "int f(S* a = { /* FIXME: x */ }, int b = 1) { return 1; }",
                "int f(S* a _ _ /* FIXME: x */ _, int b = 1) { return 1; }",
            ),
        ] {
            assert_read(source, blanked);
        }
    }

    /// Only the pointer to member at the end changes.
    #[test]
    fn what_only_looks_like_a_form_stays_as_it_is() {
        for start in [
            "while (n-- > *q && s->*p) { n--; }",
            "while (n-->*q && s->*p) { n--; }",
            "if (int* q = {}) { return s->*p; }",
            "for (int i = {}, j = 1; s->*p; ) { }",
            "g(x = {}, s->*p);",
            "g(a.x = {}, s->*p);",
            "g(*q = {}, s->*p);",
            "use(n::na = {}, s->*p);",
            "use(a ? b : c = {}, s->*p);",
            "if ((n::na = {}, c1)) { use(s->*p); }",
            "g(a b += {}, s->*p);",
        ] {
            let source = format!("int f() {{ {start} return 0; }}");
            let file = parse(&source);
            let expected = [source.clone(), source.replace("->*p", "-> p")];
            assert!(
                expected.contains(&file.source().to_owned()),
                "{}",
                file.source()
            );
        }
    }

    #[test]
    fn a_name_on_two_lines_stays_as_it_is() {
        let source = "using P = int S\\\nS::*;";
        assert_eq!(parse(source).source(), source);
    }

    #[test]
    fn conversions_to_pointers_to_members_keep_their_names() {
        for source in [
            "struct C { operator int S::*() const { return &S::x; } operator int*() const { return q; } };",
            "struct C { operator V<A, int S::*>() const { return {}; } };",
            "struct C { operator V<T (S::*)(T)>() const { return {}; } };",
            "template<> int operator->*<A>(K<A>& k, int m) { return m ? 1 : 2; }",
            "using P = __int64 S\\\nS::*;",
        ] {
            assert_eq!(parse(source).source(), source);
        }
    }

    #[test]
    fn branches_inside_template_arguments_stay() {
        let source = "using P = int V<\n#if A\n  int\n#else\n  long\n#endif\n>::*;";
        assert_eq!(parse(source).source(), source);
    }

    #[test]
    fn a_block_misread_as_a_function_does_not_undo_the_file() {
        let source = "struct W {\n  auto first(S* a = {}) -> int S::* { return nullptr; }\n  int second(S* a = {}) { if (a) { return 2; } return 1; }\n};\nint other(S* s, int S::*p, int b) { if (b) { return s->*p; } return 1; }";
        let functions = Cpp.function_units(&parse(source));
        let names: Vec<&str> = functions.iter().map(|unit| unit.name.as_str()).collect();
        assert_eq!(names, ["W::first", "W::second", "other"]);
    }

    #[test]
    fn other_errors_still_count() {
        for source in [
            "int f() { return s->*(b ? p : q); }",
            "int f() { return s.*(b ? p : q); }",
            "int f(S* a = {nullptr}) { return 0; }",
            "int f(S* a = {}) { g(1 }",
            "using P = int ::*;",
        ] {
            assert!(parse(source).has_parse_errors(), "{source}");
        }
    }

    #[test]
    fn long_files_are_read_in_reasonable_time() {
        for piece in [
            "using P = int S::*;\n",
            "int f(S* a = {}) { return s->*p; }\n",
            "V<",
            "V<int>::*",
            "S::",
            "int S::* ",
            "S::S::*S::S ",
            "g(1;\n",
        ] {
            let source = format!("using P = int S::*;\n{}", piece.repeat(2_000));
            let start = Instant::now();
            parse(&source);
            assert!(start.elapsed() < Duration::from_secs(60), "{piece:?}");
        }
    }
}
