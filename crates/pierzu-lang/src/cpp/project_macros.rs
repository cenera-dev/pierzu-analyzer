//! What the `#define` lines of a C++ project say about its export macros, which Pierzu reads like the names in
//! `ignored_macros`.

use super::lexer::{Lexer, Token};
use super::macro_definitions::definition;
use crate::IgnoredMacros;
use std::collections::{BTreeMap, HashSet};

/// What the C++ files of a project say about its macros.
#[derive(Debug, Default, Clone)]
pub struct ProjectMacros {
    /// Each name that a `#define` of the project defines, and whether every one of its definitions is an export mark.
    only_export_marks: BTreeMap<String, bool>,
    /// The names in the code of the C++ files under the analyzed root that are not generated.
    used_in_code: HashSet<String>,
    /// A file or folder could not be read, so another definition can be missing.
    is_incomplete: bool,
}

impl ProjectMacros {
    /// The `#define` lines of `source`, and the names in its code, outside the preprocessor lines, comments and
    /// literals, when `reads_uses`.
    pub(crate) fn of_source(source: &str, reads_uses: bool) -> Self {
        let mut macros = Self::default();
        let mut lexer = Lexer::new(source);
        loop {
            let start = lexer.position();
            let Some(token) = lexer.next() else {
                return macros;
            };
            match token {
                Token::Identifier(name) if reads_uses => {
                    macros.used_in_code.insert(lexer.word(&name).into_owned());
                }
                Token::Space | Token::EndOfBranch => {
                    if let Some((name, is_export_mark)) =
                        definition(&source[start..lexer.position()])
                    {
                        macros.define(name, is_export_mark);
                    }
                }
                Token::Identifier(_) | Token::Punctuation(_) | Token::Other => {}
            }
        }
    }

    /// A definition may be missing, so no name is taken for an export macro.
    pub(crate) fn incomplete() -> Self {
        Self {
            is_incomplete: true,
            ..Self::default()
        }
    }

    /// The definitions and uses of both: a name with another definition in either is no export macro.
    pub fn merged(mut self, other: Self) -> Self {
        for (name, is_mark) in other.only_export_marks {
            self.define(name, is_mark);
        }
        self.used_in_code.extend(other.used_in_code);
        self.is_incomplete |= other.is_incomplete;
        self
    }

    /// A name stays an export mark only while every definition of it is one.
    fn define(&mut self, name: String, is_export_mark: bool) {
        *self.only_export_marks.entry(name).or_insert(true) &= is_export_mark;
    }

    /// In name order, the object-like macros that every `#define` of the project defines as nothing, `__declspec(...)`,
    /// `__attribute__((...))`, `[[...]]` or calling conventions, and that the analyzed code uses, without the names of
    /// `configured`.
    pub fn export_macros(&self, configured: &IgnoredMacros) -> Vec<String> {
        if self.is_incomplete {
            return Vec::new();
        }
        self.only_export_marks
            .iter()
            .filter(|&(name, &is_mark)| {
                is_mark
                    && IgnoredMacros::may_be_export_macro(name)
                    && !configured.names().contains(name)
                    && self.used_in_code.contains(name)
            })
            .map(|(name, _)| name.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only_export_marks(source: &str) -> Vec<(String, bool)> {
        ProjectMacros::of_source(source, true)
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
        let used = ProjectMacros::of_source(source, true).used_in_code;
        let mut used: Vec<&str> = used.iter().map(String::as_str).collect();
        used.sort_unstable();
        assert_eq!(used, ["API", "f", "int", "void"]);
    }
}
