//! The `#define` lines of a C++ file, and the names its code uses, to find the macros that only mark what a library
//! exports.

use super::lexer::{Lexer, Token};
use crate::ignored_macros::CALLING_CONVENTION_KEYWORDS;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct MacroDefinitions {
    /// Each defined name, and whether every one of its definitions in the file is an export mark: object-like, with
    /// only `__declspec(...)`, `__attribute__((...))`, `[[...]]` and calling conventions in it, or nothing.
    pub(crate) only_export_marks: BTreeMap<String, bool>,
    /// The names in the code, outside the preprocessor lines, comments and literals.
    pub(crate) used_in_code: BTreeSet<String>,
}

impl MacroDefinitions {
    /// Reads the names in the code only when `reads_uses`.
    pub(crate) fn of(source: &str, reads_uses: bool) -> Self {
        let mut definitions = Self::default();
        let mut lexer = Lexer::new(source);
        loop {
            let start = lexer.position();
            let Some(token) = lexer.next() else {
                return definitions;
            };
            match token {
                Token::Identifier(name) if reads_uses => {
                    definitions
                        .used_in_code
                        .insert(lexer.word(&name).into_owned());
                }
                Token::Space | Token::EndOfBranch => {
                    let line = &source[start..lexer.position()];
                    if let Some((name, is_export_mark)) = definition(line) {
                        add_definition(&mut definitions.only_export_marks, name, is_export_mark);
                    }
                }
                Token::Identifier(_) | Token::Punctuation(_) | Token::Other => {}
            }
        }
    }
}

/// A name stays an export mark only while every definition of it is one.
pub(crate) fn add_definition(
    only_export_marks: &mut BTreeMap<String, bool>,
    name: String,
    is_export_mark: bool,
) {
    *only_export_marks.entry(name).or_insert(true) &= is_export_mark;
}

/// The name that a `#define` line defines, and whether it is an export mark.
fn definition(line: &str) -> Option<(String, bool)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn only_export_marks(source: &str) -> Vec<(String, bool)> {
        MacroDefinitions::of(source, true)
            .only_export_marks
            .into_iter()
            .collect()
    }

    fn marks(names: &[(&str, bool)]) -> Vec<(String, bool)> {
        names
            .iter()
            .map(|&(name, mark)| (name.to_owned(), mark))
            .collect()
    }

    #[test]
    fn empty_declspec_and_attribute_definitions_are_export_marks() {
        let source = "#define EMPTY\n\
                      #define EXPORT __declspec(dllexport)\n\
                      #  define VISIBLE __attribute__ ((visibility(\"default\")))\n\
                      %:define BOTH __declspec(dllexport) __attribute__((used)) // the two\n\
                      #define COMMENTED /* nothing */\n\
                      #define SPLIT __declspec( \\\n    dllimport)\n";
        assert_eq!(
            only_export_marks(source),
            marks(&[
                ("BOTH", true),
                ("COMMENTED", true),
                ("EMPTY", true),
                ("EXPORT", true),
                ("SPLIT", true),
                ("VISIBLE", true),
            ])
        );
    }

    #[test]
    fn standard_attributes_and_calling_conventions_are_export_marks() {
        let source = "#define BRACKETS [[gnu::visibility(\"default\")]]
                      #define NO_UNIQUE_ADDRESS [[msvc::no_unique_address]]
                      #define TWO [[nodiscard]] [[deprecated(\"use g\")]]
                      #define CALL __cdecl
                      #define FAST __fastcall
                      #define MIXED __declspec(dllexport) __stdcall
                      #define VECTOR [[nodiscard]] __vectorcall
";
        assert_eq!(
            only_export_marks(source),
            marks(&[
                ("BRACKETS", true),
                ("CALL", true),
                ("FAST", true),
                ("MIXED", true),
                ("NO_UNIQUE_ADDRESS", true),
                ("TWO", true),
                ("VECTOR", true),
            ])
        );
    }

    #[test]
    fn every_definition_of_a_name_must_be_an_export_mark() {
        let source = "#if defined(_WIN32)\n\
                      #define API __declspec(dllexport)\n\
                      #else\n\
                      #define API __attribute__((visibility(\"default\")))\n\
                      #endif\n\
                      #ifdef STATIC\n\
                      #define OTHER\n\
                      #else\n\
                      #define OTHER extern\n\
                      #endif\n";
        assert_eq!(
            only_export_marks(source),
            marks(&[("API", true), ("OTHER", false)])
        );
    }

    #[test]
    fn other_text_is_not_an_export_mark() {
        for line in [
            "#define CALL(x) x",
            "#define CALL() __declspec(dllexport)",
            "#define VALUE 1",
            "#define ALIAS API",
            "#define BOTH API __declspec(dllexport)",
            "#define TYPE int",
            "#define HALF __declspec(dllexport",
            "#define BARE __declspec",
            "#define ONE_PARENTHESIS __attribute__(used)",
            "#define AFTER __declspec(dllexport) static",
            "#define HALF_BRACKETS [[nodiscard]",
            "#define ONE_BRACKET [nodiscard]",
            "#define INDEX [[nodiscard]][0]",
            "#define LOOKALIKE _cdecl",
        ] {
            let definitions = only_export_marks(line);
            assert_eq!(definitions.len(), 1, "{line}");
            assert!(!definitions[0].1, "{line}");
        }
    }

    #[test]
    fn only_define_lines_define() {
        let source = "// #define IN_A_COMMENT\n\
                      /* #define IN_A_BLOCK\n*/\n\
                      const char* text = \"#define IN_A_STRING\";\n\
                      #undef GONE\n\
                      #ifdef ASKED\n\
                      #endif\n";
        assert!(only_export_marks(source).is_empty());
    }

    #[test]
    fn names_in_code_are_used_and_names_in_directives_are_not() {
        let source = "#ifndef GUARD_H\n#define GUARD_H\n#define API\nAPI int f(void); // NOTE\n";
        let used = MacroDefinitions::of(source, true).used_in_code;
        let used: Vec<&str> = used.iter().map(String::as_str).collect();
        assert_eq!(used, ["API", "f", "int", "void"]);
    }
}
