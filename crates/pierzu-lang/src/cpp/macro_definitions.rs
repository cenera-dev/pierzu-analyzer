//! Reads one `#define` line of a C++ file: the name it defines and whether it only marks what a library exports.

use super::ignored_macros::CALLING_CONVENTION_KEYWORDS;
use super::lexer::{Lexer, Token};
use std::borrow::Cow;

/// The name that a `#define` line defines, and whether it is an export mark.
pub(super) fn definition(line: &str) -> Option<(String, bool)> {
    let directive = line.strip_prefix('#').or_else(|| line.strip_prefix("%:"))?;
    if !directive.contains("define") {
        return None;
    }
    let directive: Cow<str> = match directive.contains('\\') {
        true => directive.replace("\\\r\n", "").replace("\\\n", "").into(),
        false => directive.into(),
    };
    let mut tokens = Lexer::new(&directive).filter(|token| *token != Token::Space);
    let Some(Token::Identifier(keyword)) = tokens.next() else {
        return None;
    };
    let Some(Token::Identifier(name)) = tokens.next() else {
        return None;
    };
    if &directive[keyword] != "define" {
        return None;
    }
    let is_function_like = directive[name.end..].starts_with('(');
    let is_export_mark = !is_function_like && is_export_mark(&directive, tokens);
    Some((directive[name].to_owned(), is_export_mark))
}

/// Whether the tokens are nothing, or only `__declspec(...)`, `__attribute__((...))`, `[[...]]` and calling conventions.
fn is_export_mark(text: &str, mut tokens: impl Iterator<Item = Token>) -> bool {
    loop {
        let (open, close, depth) = match tokens.next() {
            None => return true,
            Some(Token::Identifier(name)) => match &text[name] {
                "__declspec" => ('(', ')', 1),
                "__attribute__" => ('(', ')', 2),
                word if CALLING_CONVENTION_KEYWORDS.contains(&word) => continue,
                _ => return false,
            },
            Some(Token::Punctuation('[')) => ('[', ']', 2),
            Some(_) => return false,
        };
        let already_open = usize::from(open == '[');
        if !opens(&mut tokens, open, depth - already_open)
            || !closes(&mut tokens, open, close, depth)
        {
            return false;
        }
    }
}

fn opens(tokens: &mut impl Iterator<Item = Token>, open: char, count: usize) -> bool {
    (0..count).all(|_| tokens.next() == Some(Token::Punctuation(open)))
}

/// Reads up to the `close` that ends the first of the `open` ones already read.
fn closes(
    tokens: &mut impl Iterator<Item = Token>,
    open: char,
    close: char,
    mut depth: usize,
) -> bool {
    for token in tokens {
        match token {
            Token::Punctuation(c) if c == open => depth += 1,
            Token::Punctuation(c) if c == close => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return true;
        }
    }
    false
}
