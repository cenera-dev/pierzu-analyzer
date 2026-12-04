//! Splits C++ text into just enough tokens to tell code from comments, literals and preprocessor lines, before the
//! parser sees it.

use std::borrow::Cow;
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Token {
    /// Whitespace, a comment or any other preprocessor line: what may stand between a macro and its arguments.
    Space,
    /// An `#else`, `#elif` or `#endif` line: the code before it does not continue after it.
    EndOfBranch,
    Identifier(Range<usize>),
    Punctuation(char),
    Other,
}

/// The position never rests on a line splice (a backslash before a line end), except in raw strings, where a splice
/// is ordinary text.
#[derive(Clone, Copy)]
pub(super) struct Lexer<'a> {
    source: &'a str,
    at: usize,
    /// Only space so far on the line: a `#` here starts a preprocessor line.
    at_line_start: bool,
    directive_strings_reach: RawStringReach,
}

const LONGEST_RAW_DELIMITER: usize = 16;

const BRANCH_ENDS: &[&str] = &["else", "elif", "elifdef", "elifndef", "endif"];
const DIRECTIVES_BEFORE_HEADER_NAMES: &[&str] =
    &["include", "include_next", "import", "embed", "using"];
const PRAGMAS_BEFORE_HEADER_NAMES: &[&str] = &["dependency", "include_alias", "include_instead"];
const OPERATORS_BEFORE_HEADER_NAMES: &[&str] =
    &["__has_include", "__has_include_next", "__has_embed"];

impl<'a> Lexer<'a> {
    pub fn position(&self) -> usize {
        self.at
    }

    pub fn new(source: &'a str) -> Self {
        let mut lexer = Self {
            source,
            at: 0,
            at_line_start: true,
            directive_strings_reach: RawStringReach::Line,
        };
        lexer.skip_splices();
        lexer
    }

    /// A raw string on a preprocessor line other than `#define` can also go over line ends, if something closes it.
    pub fn with_long_raw_strings(source: &'a str) -> Self {
        Self {
            directive_strings_reach: RawStringReach::FileIfClosed,
            ..Self::new(source)
        }
    }

    fn code(&mut self, first: char, reach: RawStringReach) -> Token {
        if matches!(first, '"' | '\'') {
            self.skip_quoted();
        } else if self.at_number() {
            self.skip_number();
        } else if self.at_identifier() {
            let name = self.identifier();
            if !self.skip_prefixed_literal(&name, reach) {
                return Token::Identifier(name);
            }
        } else {
            self.advance();
            return Token::Punctuation(first);
        }
        Token::Other
    }

    /// `%:` is another spelling of `#`.
    fn at_preprocessor_line(&self) -> bool {
        self.at_line_start && (self.peek() == Some('#') || self.looking_at('%', ':'))
    }

    fn peek(&self) -> Option<char> {
        self.source[self.at..].chars().next()
    }

    fn peek_on_line(&self) -> Option<char> {
        self.peek().filter(|&c| c != '\n')
    }

    fn peek_second(&self) -> Option<char> {
        let mut ahead = *self;
        ahead.advance();
        ahead.peek()
    }

    fn looking_at(&self, first: char, second: char) -> bool {
        self.peek() == Some(first) && self.peek_second() == Some(second)
    }

    fn advance(&mut self) {
        self.at += self.peek().map_or(0, char::len_utf8);
        self.skip_splices();
    }

    fn skip_splices(&mut self) {
        let rest = &self.source[self.at..];
        let mut after = rest;
        while let Some(next) = after
            .strip_prefix("\\\n")
            .or_else(|| after.strip_prefix("\\\r\n"))
        {
            after = next;
        }
        self.at += rest.len() - after.len();
    }

    fn skip_until(&mut self, reached: impl Fn(&Self) -> bool) {
        while self.peek().is_some() && !reached(self) {
            self.advance();
        }
    }

    fn skip_while_on_line(&mut self, wanted: impl Fn(char) -> bool) {
        while self.peek_on_line().is_some_and(&wanted) {
            self.advance();
        }
    }

    /// The name at `range` without the splices inside it.
    pub(super) fn word(&self, range: &Range<usize>) -> Cow<'a, str> {
        let word = &self.source[range.clone()];
        if word.contains('\\') {
            word.replace("\\\r\n", "").replace("\\\n", "").into()
        } else {
            word.into()
        }
    }

    fn skip_space(&mut self) -> bool {
        if self.looking_at('/', '/') {
            self.skip_until(|lexer| lexer.peek() == Some('\n'));
        } else if self.looking_at('/', '*') {
            self.advance();
            self.advance();
            self.skip_until(|lexer| lexer.looking_at('*', '/'));
            self.advance();
            self.advance();
        } else if self.peek().is_some_and(char::is_whitespace) {
            self.at_line_start |= self.peek() == Some('\n');
            self.advance();
        } else {
            return false;
        }
        true
    }

    fn preprocessor_line(&mut self) -> Token {
        self.at_line_start = false;
        self.skip_while_on_line(|c| matches!(c, '#' | '%' | ':'));
        while self.peek_on_line().is_some() && self.skip_space() {}
        let directive = self.identifier();
        if self.word(&directive) == "define" {
            while self.peek_on_line().is_some() {
                self.next();
            }
        } else {
            self.skip_line_of(&directive);
        }
        if BRANCH_ENDS.contains(&&*self.word(&directive)) {
            Token::EndOfBranch
        } else {
            Token::Space
        }
    }

    fn skip_line_of(&mut self, directive: &Range<usize>) {
        let directive = self.word(directive);
        if DIRECTIVES_BEFORE_HEADER_NAMES.contains(&&*directive) {
            self.skip_header_names();
        }
        let before_header_names = if directive == "pragma" {
            PRAGMAS_BEFORE_HEADER_NAMES
        } else {
            OPERATORS_BEFORE_HEADER_NAMES
        };
        while let Some(next) = self.peek_on_line() {
            if !self.skip_space()
                && let Token::Identifier(word) = self.code(next, self.directive_strings_reach)
                && before_header_names.contains(&&*self.word(&word))
            {
                self.skip_header_names();
            }
        }
    }

    /// Skips `<...>` names, whose `/*`, `//` and quotes mean nothing.
    fn skip_header_names(&mut self) {
        while let Some(next) = self.peek_on_line() {
            match next {
                '<' => {
                    self.skip_while_on_line(|c| c != '>');
                    if self.peek() == Some('>') {
                        self.advance();
                    }
                }
                '(' | ',' => self.advance(),
                _ if self.skip_space() => {}
                _ => return,
            }
        }
    }

    /// A literal without its closing quote ends with its line.
    fn skip_quoted(&mut self) {
        let quote = self.peek();
        self.advance();
        while let Some(c) = self.peek_on_line() {
            self.advance();
            if Some(c) == quote {
                self.skip_literal_suffix();
                return;
            }
            if c == '\\' && self.peek() != Some('\n') {
                self.advance();
            }
        }
    }

    /// Skips the quoted text after an encoding prefix (`u8"..."`, `LR"(...)"`); false when `word` is not one.
    fn skip_prefixed_literal(&mut self, word: &Range<usize>, reach: RawStringReach) -> bool {
        let Some(quote @ ('"' | '\'')) = self.peek() else {
            return false;
        };
        match &*self.word(word) {
            "R" | "LR" | "uR" | "UR" | "u8R" if quote == '"' => self.skip_raw_string(reach),
            "L" | "u" | "U" | "u8" => self.skip_quoted(),
            _ => return false,
        }
        true
    }

    fn skip_raw_string(&mut self, reach: RawStringReach) {
        match (raw_string(&self.source[self.at..], reach), reach) {
            (RawString::Closed(length), _) => {
                self.at += length;
                self.skip_splices();
                self.skip_literal_suffix();
            }
            (RawString::Open, RawStringReach::File) => self.at = self.source.len(),
            (RawString::Open, RawStringReach::Line | RawStringReach::FileIfClosed) => {
                self.skip_while_on_line(|_| true)
            }
            (RawString::BadDelimiter, _) => self.skip_quoted(),
        }
    }

    /// A name right after a literal belongs to it (`10_km`, `"text"s`).
    fn skip_literal_suffix(&mut self) {
        self.identifier();
    }

    fn at_number(&self) -> bool {
        let is_digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        is_digit(self.peek()) || (self.peek() == Some('.') && is_digit(self.peek_second()))
    }

    fn skip_number(&mut self) {
        self.advance();
        while let Some(c) = self.peek() {
            match c {
                'e' | 'E' | 'p' | 'P' if matches!(self.peek_second(), Some('+' | '-')) => {
                    self.advance()
                }
                '\'' if self.peek_second().is_some_and(continues_identifier) => {}
                '.' => {}
                _ if self.at_identifier() => {}
                _ => return,
            }
            self.advance();
        }
    }

    /// Also at a `\u` or `\U` escape, which spells a letter of an identifier.
    fn at_identifier(&self) -> bool {
        self.peek().is_some_and(continues_identifier)
            || self.looking_at('\\', 'u')
            || self.looking_at('\\', 'U')
    }

    /// The end of the `\u{...}` escape at the position.
    fn delimited_escape(&self) -> Option<usize> {
        if !self.looking_at('\\', 'u') {
            return None;
        }
        let mut ahead = *self;
        ahead.advance();
        ahead.advance();
        if ahead.peek() != Some('{') {
            return None;
        }
        ahead.advance();
        ahead.skip_while_on_line(|c| c.is_ascii_hexdigit());
        (ahead.peek() == Some('}')).then_some(ahead.at + 1)
    }

    /// The identifier at the position, splices inside it included; empty when there is none.
    fn identifier(&mut self) -> Range<usize> {
        let start = self.at;
        let mut end = start;
        while self.at_identifier() {
            let one_character = self.at + self.peek().map_or(0, char::len_utf8);
            end = self.delimited_escape().unwrap_or(one_character);
            while self.at < end {
                self.advance();
            }
        }
        start..end
    }
}

impl Iterator for Lexer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        let first = self.peek()?;
        if self.at_preprocessor_line() {
            Some(self.preprocessor_line())
        } else if self.skip_space() {
            Some(Token::Space)
        } else {
            self.at_line_start = false;
            Some(self.code(first, RawStringReach::File))
        }
    }
}

pub(super) fn without_splices_at_end(mut text: &str) -> &str {
    while let Some(before) = text
        .strip_suffix("\\\n")
        .or_else(|| text.strip_suffix("\\\r\n"))
    {
        text = before;
    }
    text
}

/// Wider than C++ allows, so a listed name next to any of these is never taken for the whole name.
fn continues_identifier(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$' || !(c.is_ascii() || c.is_whitespace())
}

/// How far a raw string can go when nothing closes it before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RawStringReach {
    File,
    FileIfClosed,
    Line,
}

enum RawString {
    /// With its length in bytes, quotes included.
    Closed(usize),
    Open,
    BadDelimiter,
}

/// The raw string at the start of `text`, after its prefix. Reads no further than it can reach.
fn raw_string(text: &str, reach: RawStringReach) -> RawString {
    let quoted = &text[1..];
    let is_delimiter = |c: &char| c.is_ascii_graphic() && !matches!(c, '(' | ')' | '\\' | '"');
    let length = quoted
        .chars()
        .take(LONGEST_RAW_DELIMITER)
        .take_while(is_delimiter)
        .count();
    let (delimiter, body) = quoted.split_at(length);
    if !body.starts_with('(') {
        return RawString::BadDelimiter;
    }
    let close = format!("){delimiter}\"");
    let ends_line = |at: usize| reach == RawStringReach::Line && body[at..].starts_with('\n');
    body.match_indices([')', '\n'])
        .map(|(at, _)| at)
        .take_while(|&at| !ends_line(at))
        .find(|&at| body[at..].starts_with(&close))
        .map_or(RawString::Open, |at| {
            RawString::Closed(1 + length + at + close.len())
        })
}
