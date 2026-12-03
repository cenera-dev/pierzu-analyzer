//! Valid code that the grammar cannot read, but reads right when a part of it is blank space.

mod directive_lines;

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
        code.directive_forms(&errors)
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
    /// The preprocessor lines, which are no tokens.
    directives: Vec<Range<usize>>,
}

impl<'a> Code<'a> {
    fn new(source: &'a str) -> Self {
        let mut lexer = Lexer::new(source);
        let (mut tokens, mut directives) = (Vec::new(), Vec::new());
        loop {
            let start = lexer.position();
            let Some(token) = lexer.next() else {
                break;
            };
            let bytes = start..lexer.position();
            if token != Token::Space {
                tokens.push((token, bytes));
            } else if source[start..].starts_with(['#', '%']) {
                directives.push(bytes);
            }
        }
        Self {
            source,
            tokens,
            directives,
        }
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
        let enumerator_macros = self.enumerator_macros(&statement);
        let undefs_in_enum = self.undefs_before_enumerators(&statement);
        statement
            .clone()
            .filter_map(|at| self.form_at(at, statement.start))
            .chain(instantiation)
            .chain(enumerator_macros)
            .filter_map(|tokens| self.parts(tokens))
            .chain(undefs_in_enum)
            .collect()
    }

    /// The calls `LIST(MACRO)` in the braces of an enum, outside parentheses, which expand to enumerators that the
    /// grammar does not see; nothing in an enum is measured.
    fn enumerator_macros(&self, statement: &Range<usize>) -> Vec<Range<usize>> {
        if !self.opens_enum(statement.start) {
            return Vec::new();
        }
        let mut depth = 0usize;
        let mut calls: Vec<Range<usize>> = Vec::new();
        for at in statement.clone() {
            let follows_call = calls.last().is_some_and(|call| call.end == at);
            if depth == 0 && self.is_enumerator_call(statement, at, follows_call) {
                calls.push(at..at + 4);
            }
            if self.is(at, '(') {
                depth += 1;
            } else if self.is(at, ')') {
                depth = depth.saturating_sub(1);
            }
        }
        calls
    }

    /// The `#undef NAME` of the `#undef` lines right before an enumerator in the braces of the enum that `statement`
    /// opens: the grammar reads no enumerator after them. Nothing in an enum is measured.
    fn undefs_before_enumerators(&self, statement: &Range<usize>) -> Vec<Vec<Range<usize>>> {
        if !self.opens_enum(statement.start) {
            return Vec::new();
        }
        let directive_before = |at: usize| {
            let start = self.tokens[at].1.start;
            let last = self
                .directives
                .partition_point(|directive| directive.start < start);
            let directive = &self.directives[last.checked_sub(1)?];
            (directive.start >= self.tokens[at - 1].1.end).then_some(directive)
        };
        statement
            .clone()
            .filter(|&at| self.is_name(at))
            .filter_map(directive_before)
            .filter_map(|directive| self.undef_name(directive))
            .map(|undef| vec![undef])
            .collect()
    }

    /// A call with one name where an enumerator can start, before a name or the end of the enum.
    fn is_enumerator_call(&self, statement: &Range<usize>, at: usize, follows_call: bool) -> bool {
        let follows = at == statement.start || self.is(at - 1, ',') || follows_call;
        let ends = at + 4 == statement.end || self.is_name(at + 4);
        follows && ends && self.is_call_with_one_name(at)
    }

    fn is_call_with_one_name(&self, at: usize) -> bool {
        self.is_name(at) && self.is(at + 1, '(') && self.is_name(at + 2) && self.is(at + 3, ')')
    }

    /// The statement at `first` follows the `{` of `enum`, `enum class Name : type` or `typedef enum`, which starts a
    /// statement: a return type `-> enum E {` opens a function.
    fn opens_enum(&self, first: usize) -> bool {
        let Some(brace) = first.checked_sub(1).filter(|&brace| self.is(brace, '{')) else {
            return false;
        };
        let head = (0..brace)
            .rev()
            .take(MOST_TOKENS_BACK)
            .take_while(|&at| self.is_name(at) || self.is(at, ':'))
            .last();
        head.is_some_and(|start| {
            let key = start + usize::from(self.is_word(start, &["typedef"]));
            let starts_statement = start
                .checked_sub(1)
                .is_none_or(|before| self.ends_statement(before));
            self.is_word(key, &["enum"]) && starts_statement
        })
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
        if self.are(at, ['[', '[']) && !self.follows_attribute(at) {
            let mut end = self.end_of_attribute(at)?;
            while self.are(end + 1, ['[', '[']) {
                end = self.end_of_attribute(end + 1)?;
            }
            let is_read_without_it = self.follows_enum_key(at, first) || self.precedes_friend(end);
            return is_read_without_it.then_some(at..end + 1);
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

    /// A list of attributes in a row is one form, from the first.
    fn follows_attribute(&self, at: usize) -> bool {
        at.checked_sub(1).is_some_and(|before| self.is(before, ']'))
    }

    /// `friend` just after the attributes that end at `end`, where the grammar takes none.
    fn precedes_friend(&self, end: usize) -> bool {
        self.is_word(end + 1, &["friend"])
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
        self.tokens
            .get(at)
            .is_some_and(|(token, _)| matches!(token, Token::Identifier(_)))
    }

    fn is_word(&self, at: usize, words: &[&str]) -> bool {
        match self.tokens.get(at) {
            Some((Token::Identifier(word), _)) => words.contains(&&self.source[word.clone()]),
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
    fn an_attribute_before_friend_is_read() {
        for (source, blanked) in [
            (
                "struct T {\n  [[deprecated]] friend std::ostream& operator<<(std::ostream& os, const T&) { return os; }\n};",
                "struct T {\n  ______________ friend std::ostream& operator<<(std::ostream& os, const T&) { return os; }\n};",
            ),
            (
                "struct U {\n  [[nodiscard, deprecated(\"x\")]] friend int f(U) { return 1; }\n};",
                "struct U {\n  ______________________________ friend int f(U) { return 1; }\n};",
            ),
            (
                "struct W {\n  [[nodiscard]] [[deprecated]] friend int f(W) { return 1; }\n};",
                "struct W {\n  ____________________________ friend int f(W) { return 1; }\n};",
            ),
        ] {
            assert_read(source, blanked);
            let functions = Cpp.function_units(&parse(source));
            assert_eq!(functions.len(), 1, "{source}");
        }
        let friend_without_error =
            "struct V {\n  friend int g(V) { return 2; }\n};\n[[nodiscard]] int h();";
        assert_eq!(parse(friend_without_error).source(), friend_without_error);
        for unfinished in ["[[nodiscard]]", "int f(\n[[nodiscard]] [[deprecated]]"] {
            assert_eq!(parse(unfinished).source(), unfinished);
        }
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
    fn a_list_of_enumerators_from_a_macro_is_read() {
        let macros = "#define RESULTS(X) X(RESULT_OK, 0) X(RESULT_FAILED, -1)\n\
                      #define RESULT_CONSTANT(name, number) name = number,\n";
        for (enumeration, call) in [
            (
                "enum { RESULTS(RESULT_CONSTANT) };",
                "RESULTS(RESULT_CONSTANT)",
            ),
            (
                "enum class Code : int { RESULTS(RESULT_CONSTANT) LAST };",
                "RESULTS(RESULT_CONSTANT)",
            ),
            (
                "enum Other { FIRST, RESULTS(RESULT_CONSTANT) };",
                "RESULTS(RESULT_CONSTANT)",
            ),
            (
                "typedef enum {\n#define CONSTANT(name, number) name = number,\n  RESULTS(CONSTANT)\n\
                 #undef CONSTANT\n} Result;",
                "RESULTS(CONSTANT)",
            ),
        ] {
            let source = format!("{macros}{enumeration}\nint g() {{ return 2; }}");
            let file = parse(&source);
            assert!(!file.has_parse_errors(), "{source}");
            let blanked = enumeration.replace(call, &" ".repeat(call.len()));
            assert_eq!(
                file.source(),
                format!("{macros}{blanked}\nint g() {{ return 2; }}")
            );
        }
    }

    #[test]
    fn a_macro_call_outside_an_enum_stays() {
        for source in [
            "#define RESULTS(X) X(1) X(2)\n#define COUNT(number) +1\n\
             int f() { return 0 RESULTS(COUNT); }",
            "enum E { A };\n#define CALL(e)\nint f(enum E e) { CALL(e) int y = 0; return y; }",
            "enum E { A };\n#define CALL(e)\nauto f(E e) -> enum E { CALL(e) int y = 0; return A; }",
        ] {
            assert_eq!(parse(source).source(), source);
        }
    }

    #[test]
    fn a_macro_call_in_the_value_of_an_enumerator_stays() {
        let source = "#define RESULTS(X) X(OK, 0)\n#define CONSTANT(name, number) name = number,\n\
                      #define LIMIT(x) 5\nenum { RESULTS(CONSTANT) LAST = (int)LIMIT(x) };";
        let blanked = source.replace("RESULTS(CONSTANT) LAST", "                  LAST");
        assert_eq!(parse(source).source(), blanked);
    }

    #[test]
    fn an_extern_that_is_no_instantiation_stays() {
        let source = "struct S {};\ntemplate <class T> struct V {};\nextern int V<int S::*>::*q;";
        let blanked = "struct S {};\ntemplate <class T> struct V {};\nextern int _____________*q;";
        assert_read(source, blanked);
    }

    #[test]
    fn an_undef_between_enumerators_is_read_as_blank_space() {
        assert_read(
            "#define X 1\nenum E {\n  A,\n#undef X\n  COUNT\n};\nint f() { return 1; }\n",
            "#define X 1\nenum E {\n  A,\n________\n  COUNT\n};\nint f() { return 1; }\n",
        );
        assert_read(
            "enum class F {\n  A = 1,\n#undef Y\n  B = 2\n};\n",
            "enum class F {\n  A = 1,\n________\n  B = 2\n};\n",
        );
        assert_read(
            "enum G {\n  A,\n#undef X // not used below\n  B\n};\n",
            "enum G {\n  A,\n________ // not used below\n  B\n};\n",
        );
    }

    #[test]
    fn a_pragma_between_enumerators_stays() {
        let source = "enum E {\n  A,\n#pragma warning(disable : 4100)\n  B\n};\n";
        let file = parse(source);
        assert!(file.has_parse_errors());
        assert!(file.blanked_code().is_empty());
    }

    #[test]
    fn a_block_comment_inside_a_long_define_is_read_as_blank_space() {
        let sources = [
            "#define REGISTER(a) \\\n  int a; \\\n  /* NOLINTNEXTLINE(x) */ \\\n  static int b\nint f() { return 1; }\n",
            "#define SUM \\\n  1 /* first */ + 2\nint g() { return SUM; }\n",
        ];
        for source in sources {
            let comment = &source[source.find("/*").unwrap()..source.find("*/").unwrap() + 2];
            let blanked = source.replace(comment, &"_".repeat(comment.len()));
            assert_read(source, &blanked);
        }
    }

    #[test]
    fn a_comment_that_ends_a_long_define_or_spans_lines_stays() {
        for source in [
            "#define A \\\n  1 /* last */\nint f() { return A; }\n",
            "#define B \\\n  1 /* two\n  lines */ + 2\nint f() { return B; }\n",
            "#define C \\\n  1 // note \\\n  + 2\nint f() { return C; }\n",
            "#define D \\\n  1 /* two\n  lines */ + 2 /* NOLINT(x) */ + 3\nint f() { return D; }\n",
        ] {
            assert!(parse(source).blanked_code().is_empty(), "{source}");
        }
    }

    #[test]
    fn a_namespace_opened_in_two_branches_is_read() {
        let inline = "#ifdef __cpp_exceptions\nnamespace sella::inline with_exceptions {\n#else\n\
                      namespace sella::inline without_exceptions {\n#endif\n\
                      struct Allocator { int size() const { return 1; } };\nint g() { return 2; }\n\
                      }  // namespace sella::inline with_exceptions\nint h() { return 3; }\n";
        let plain = "#if defined(USE_FAST)\nnamespace fast {\n#else\nnamespace slow {\n#endif\n\
                     int g() { return 2; }\n}  // namespace\nint h() { return 3; }\n";
        for (source, blanked_lines, names) in [
            (
                inline,
                &[
                    "#ifdef __cpp_exceptions",
                    "#else",
                    "namespace sella::inline without_exceptions {",
                    "#endif",
                ],
                &[
                    "sella::with_exceptions::Allocator::size",
                    "sella::with_exceptions::g",
                    "h",
                ][..],
            ),
            (
                plain,
                &[
                    "#if defined(USE_FAST)",
                    "#else",
                    "namespace slow {",
                    "#endif",
                ],
                &["fast::g", "h"],
            ),
        ] {
            let file = parse(source);
            assert!(!file.has_parse_errors(), "{source}");
            let blanked = blanked_lines.iter().fold(source.to_owned(), |text, line| {
                text.replacen(
                    &format!("{line}\n"),
                    &format!("{}\n", " ".repeat(line.len())),
                    1,
                )
            });
            assert_eq!(file.source(), blanked);
            assert_eq!(names_of(source), names, "{source}");
        }
    }

    #[test]
    fn namespaces_opened_in_two_branches_twice_are_read() {
        let pair = |name: &str| {
            format!(
                "#ifdef A\nnamespace a {{\n#else\nnamespace b {{\n#endif\nint {name}() {{ return 1; }}\n}}\n"
            )
        };
        let source = format!("{}{}int h() {{ return 3; }}\n", pair("g"), pair("k"));
        assert!(!parse(&source).has_parse_errors());
        assert_eq!(names_of(&source), ["a::g", "a::k", "h"]);
    }

    #[test]
    fn a_namespace_after_if_0_is_not_paired() {
        let source = "#if 0\nnamespace old_api {\n#else\nnamespace api {\n#endif\n\
                      int g() { return 1; }\n}\nint h() { return 3; }\n";
        assert_eq!(parse(source).source(), source);
    }

    #[test]
    fn namespaces_that_close_in_their_branches_stay() {
        for source in [
            "#ifdef A\nnamespace a {\nint g() { return 1; }\n}\n#else\nnamespace b {\n\
             int g() { return 2; }\n}\n#endif\nint h() { return 3; }\n",
            "#ifdef A\nnamespace a {\n#else\nnamespace b {\n#endif\nint g() { return 1; }\n\
             #ifdef A\n}\n#else\n}\n#endif\nint h() { return 3; }\n",
            "#ifdef A\nnamespace x {\n#else\nnamespace y { namespace z {\n#endif\nint g() { return 1; }\n\
             #ifdef A\n}\n#else\n} }\n#endif\nint h() { return 3; }\n",
        ] {
            assert_eq!(parse(source).source(), source);
        }
    }

    fn names_of(source: &str) -> Vec<String> {
        Cpp.function_units(&parse(source))
            .into_iter()
            .map(|unit| unit.name)
            .collect()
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
            crate::parse::parse_without_limits(&Cpp, "a.cpp", source);
            assert!(start.elapsed() < Duration::from_secs(60), "{piece:?}");
        }
    }
}
