//! Where C++ code uses the macros Pierzu ignores: built-in calling conventions and listed names. Nothing is preprocessed.

use super::lexer::{Lexer, Token};
use crate::IgnoredNames;
use std::ops::Range;

/// The `names` (of ignored macros) in `source` directly before what an export macro decorates, or before the `*` of a pointer to a
/// function, in source order. A name anywhere else is part of the code, and blanking it could make that code unreadable.
pub(super) fn ignored_macro_uses(source: &str, names: &IgnoredNames) -> Vec<Range<usize>> {
    if !names.may_occur_in(source) {
        return Vec::new();
    }
    Code::new(source).uses(names)
}

struct Code<'a> {
    source: &'a str,
    tokens: Vec<Token>,
}

const OPERATOR_WORDS: &[&str] = &[
    "and", "and_eq", "bitand", "bitor", "compl", "not", "not_eq", "or", "or_eq", "xor", "xor_eq",
];

/// Words before a value or a name, which the listed name may be.
const BEFORE_VALUES: &[&str] = &[
    "alignof",
    "case",
    "co_await",
    "co_return",
    "co_yield",
    "delete",
    "do",
    "goto",
    "new",
    "operator",
    "requires",
    "return",
    "sizeof",
    "throw",
];

impl<'a> Code<'a> {
    fn new(source: &'a str) -> Self {
        let tokens = Lexer::new(source)
            .filter(|token| *token != Token::Space)
            .collect();
        Self { source, tokens }
    }

    fn uses(&self, names: &IgnoredNames) -> Vec<Range<usize>> {
        let listed = |at: usize| self.word(at).is_some_and(|word| names.contains(word));
        let mut uses = Vec::new();
        let mut start = 0;
        while start < self.tokens.len() {
            let mut end = start;
            while listed(end) {
                end += 1;
            }
            let decorated = if self.is(end, '(') {
                end.saturating_sub(1)
            } else {
                end
            };
            if decorated > start && self.is_ignored(start, decorated) {
                uses.extend((start..decorated).filter_map(|at| self.range(at)));
            }
            start = end + 1;
        }
        uses
    }

    /// Whether the listed names from `start` up to `decorated` decorate what stands there.
    fn is_ignored(&self, start: usize, decorated: usize) -> bool {
        (self.can_be_decorated(decorated) || self.declares_function_pointer(start, decorated))
            && !self.follows_value_syntax(start)
            && !self.is_explicit_instantiation(start)
            && !self.names_final_class(start, decorated)
    }

    fn can_be_decorated(&self, at: usize) -> bool {
        self.is(at, '~')
            || self.are(at, ['[', '['])
            || self
                .word(at)
                .is_some_and(|word| word != "else" && !OPERATOR_WORDS.contains(&word))
    }

    /// `void (CALLBACK *callback)(int)`, `void (CALLBACK *)(int)`, `void (CALLBACK * const table[2])(int)`: where a
    /// calling convention stands in a pointer to a function.
    fn declares_function_pointer(&self, start: usize, decorated: usize) -> bool {
        let after_type = start.checked_sub(2).is_some_and(|type_end| {
            self.is(type_end + 1, '(')
                && (self.is(type_end, '>') || self.can_be_decorated(type_end))
                && !self.follows_value_syntax(type_end + 1)
        });
        if !after_type || !self.is(decorated, '*') {
            return false;
        }
        let mut at = decorated + 1;
        while self.is(at, '*') || matches!(self.word(at), Some("const" | "volatile")) {
            at += 1;
        }
        at += usize::from(self.word(at).is_some());
        if self.is(at, '[') {
            let Some(close) = self.closing_bracket(at) else {
                return false;
            };
            at = close + 1;
        }
        self.are(at, [')', '('])
    }

    /// The `]` of the array size that opens at `open`, when nothing but a size stands between them.
    fn closing_bracket(&self, open: usize) -> Option<usize> {
        let size = self.tokens.get(open + 1..)?.iter().position(|token| {
            !matches!(
                token,
                Token::Identifier(_) | Token::Other | Token::Punctuation('+' | '-' | '*')
            )
        })?;
        let close = open + 1 + size;
        self.is(close, ']').then_some(close)
    }

    fn follows_value_syntax(&self, at: usize) -> bool {
        let after_word = at.checked_sub(1).and_then(|before| self.word(before));
        let after_two = at.checked_sub(2);
        after_word
            .is_some_and(|word| BEFORE_VALUES.contains(&word) || OPERATOR_WORDS.contains(&word))
            || at.checked_sub(1).is_some_and(|before| self.is(before, '!'))
            || after_two.is_some_and(|two| {
                [[':', ':'], ['&', '&'], ['|', '|']]
                    .into_iter()
                    .any(|pair| self.are(two, pair))
            })
    }

    /// `template class API X<int>;`, `extern template API void f(int);`: the grammar reads the second better with the name; for
    /// the first it makes no difference.
    fn is_explicit_instantiation(&self, at: usize) -> bool {
        let before = |distance| at.checked_sub(distance).and_then(|at| self.word(at));
        let of_class = self.follows_class_key(at) && before(2) == Some("template");
        let declared_elsewhere = before(1) == Some("template") && before(2) == Some("extern");
        of_class || declared_elsewhere
    }

    /// `struct API final {`: here the listed name is the class.
    fn names_final_class(&self, start: usize, decorated: usize) -> bool {
        self.follows_class_key(start)
            && self.word(decorated) == Some("final")
            && (self.is(decorated + 1, '{') || self.is(decorated + 1, ':'))
    }

    fn follows_class_key(&self, at: usize) -> bool {
        at.checked_sub(1)
            .and_then(|before| self.word(before))
            .is_some_and(|word| matches!(word, "class" | "struct" | "union"))
    }

    fn range(&self, at: usize) -> Option<Range<usize>> {
        match self.tokens.get(at)? {
            Token::Identifier(range) => Some(range.clone()),
            _ => None,
        }
    }

    fn word(&self, at: usize) -> Option<&'a str> {
        self.range(at).map(|range| &self.source[range])
    }

    fn is(&self, at: usize, punctuation: char) -> bool {
        self.tokens.get(at) == Some(&Token::Punctuation(punctuation))
    }

    fn are(&self, at: usize, pair: [char; 2]) -> bool {
        self.is(at, pair[0]) && self.is(at + 1, pair[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IgnoredMacros;
    use std::time::{Duration, Instant};

    fn macros() -> IgnoredMacros {
        IgnoredMacros::new(["API".to_owned(), "R".to_owned()]).unwrap()
    }

    /// `source` with every use of `API` and `R` replaced by underscores.
    fn marked(source: &str) -> String {
        let mut text = source.to_owned();
        for range in ignored_macro_uses(source, macros().names()) {
            let underscores = "_".repeat(range.len());
            text.replace_range(range, &underscores);
        }
        text
    }

    #[track_caller]
    fn assert_marked(cases: &[(&str, &str)]) {
        for (source, expected) in cases {
            assert_eq!(marked(source), *expected, "{source:?}");
        }
    }

    #[track_caller]
    fn assert_untouched(sources: &[&str]) {
        for source in sources {
            assert_eq!(marked(source), *source, "{source:?}");
        }
    }

    #[test]
    fn whole_identifiers_are_found_wherever_there_is_code() {
        assert_marked(&[
            ("API void f();", "___ void f();"),
            ("class API Foo {};", "class ___ Foo {};"),
            ("struct API [[a]] S {};", "struct ___ [[a]] S {};"),
            (
                "API\ntemplate <class T> T f();",
                "___\ntemplate <class T> T f();",
            ),
            ("API API int x;", "___ ___ int x;"),
            ("extern \"C\" API int x;", "extern \"C\" ___ int x;"),
            ("extern \"C\" { API int x; }", "extern \"C\" { ___ int x; }"),
        ]);
    }

    #[test]
    fn longer_identifiers_and_other_case_are_not_the_name() {
        assert_untouched(&[
            "MY_API x;",
            "API2 x;",
            "api x;",
            "API$ x;",
            "$API x;",
            "\u{e9}API x;",
            "API\u{e9} x;",
            "API\u{301} x;",
            "\u{301}API x;",
            "API\u{b2} x;",
            "API\\u00e9 x;",
            "\\u00e9API x;",
            "int \\u{e9}API = 1;",
            "int API\\u{e9} = 1;",
            "\\u{e\\\n9}API x;",
            "\\U000000e9API x;",
        ]);
    }

    #[test]
    fn comments_are_not_code() {
        assert_untouched(&[
            "// API",
            "/* API\n API */",
            "// a \\\n API",
            "// a \\\r\n API",
            "/\\\n/ API",
            "/**/ /*API*/",
            "/* never closed API",
        ]);
        assert_marked(&[
            ("/* a *//* b */API x;", "/* a *//* b */___ x;"),
            ("/*/ API */ API x;", "/*/ API */ ___ x;"),
            ("// a\nAPI x;", "// a\n___ x;"),
            ("// a\r\nAPI x;", "// a\r\n___ x;"),
        ]);
    }

    #[test]
    fn strings_and_character_literals_are_not_code() {
        assert_untouched(&[
            "\"API\"",
            "\"\\\" API\"",
            "\"a\\\nAPI\"",
            "\"a\\\r\nAPI\"",
            "'API'",
            "'\\'API'",
            "u8\"API\"",
            "L'API'",
            "u8\\\n\"API\"",
            "\"unit\"API",
            "'c'API",
        ]);
        assert_marked(&[
            ("\"a\"; API x \"b\"", "\"a\"; ___ x \"b\""),
            ("'\"' API x '\"'", "'\"' ___ x '\"'"),
            ("'\\\\' API x", "'\\\\' ___ x"),
            ("\"a API\nAPI x;", "\"a API\n___ x;"),
            ("'a API\r\nAPI x;", "'a API\r\n___ x;"),
        ]);
    }

    #[test]
    fn raw_strings_are_not_code() {
        assert_untouched(&[
            "R\"(API)\"",
            "R\"(\")\\\" API)\"",
            "u8R\"x( API )\" API )x\"",
            "u8\\\nR\"( \" API)\"",
            "LR\"(\n#API\nAPI\n)\"",
            "R\"(x)\"API",
            "R\"(never closed API",
            "R\"(\\\nAPI)\"",
        ]);
        assert_marked(&[
            ("R\"d(x)d\" API x;", "R\"d(x)d\" ___ x;"),
            (
                "R\"0123456789abcdef(\" API)0123456789abcdef\" API x",
                "R\"0123456789abcdef(\" API)0123456789abcdef\" ___ x",
            ),
            ("APIR\"(x)\" API x;", "APIR\"(x)\" ___ x;"),
            ("R x;", "_ x;"),
        ]);
    }

    #[test]
    fn numbers_keep_their_separators_and_suffixes() {
        assert_untouched(&["1API", "1'000API", "0x1'API", "1e+API", ".5API"]);
        assert_marked(&[
            ("x = 1'000; API y 'a'", "x = 1'000; ___ y 'a'"),
            ("1'0'0 API x '1'", "1'0'0 ___ x '1'"),
        ]);
    }

    #[test]
    fn preprocessor_lines_are_not_code() {
        assert_untouched(&[
            "#define API",
            "  # define API x",
            "#if API",
            "#define X \\\n API",
            "#define X \\\r\n API",
            "/* a */ #define API",
            "/*\n*/ #define API",
            "%:define API",
            "#define X /*\n*/ API",
            "#define X \"/*\" API",
            "#error don't API",
            "x;\n\t#undef API",
            "#\\\ndefine API",
        ]);
        assert_marked(&[
            (
                "#if X\nAPI int f;\n#else\nAPI int g;\n#endif\nAPI int h;",
                "#if X\n___ int f;\n#else\n___ int g;\n#endif\n___ int h;",
            ),
            ("x # API y", "x # ___ y"),
            ("x /*\n*/ # API y", "x /*\n*/ # ___ y"),
            ("#error don't\nAPI x;", "#error don't\n___ x;"),
            ("#define X 1 // a\r\nAPI x;", "#define X 1 // a\r\n___ x;"),
        ]);
    }

    #[test]
    fn a_preprocessor_line_other_than_define_ends_at_its_line_break() {
        for line in [
            "#include <a/*b.h>",
            "#include <a//b.h>",
            "#include \"a/*b.h\"",
            "#include <a'b.h>",
            "#include <never/*closed",
            "#include /* a */ <b/*c.h>",
            "#include_next <a/*b.h>",
            "#import <a/*b.h>",
            "#embed <a/*b.bin> limit(1)",
            "#if __has_include(<a/*b.h>)",
            "#if __has_include ( <a/*b.h> ) && __has_include(<c/*d.h>)",
            "#elif __has_embed(<a/*b.h>)",
            "#pragma GCC dependency <a/*b.h>",
            "#pragma include_alias(<a/*b.h>, <c/*d.h>)",
            "#pragma clang include_instead(<a/*b.h>)",
            "#pragma region R\"(x",
            "#pragma message(R\"(a \" /* b)\")",
            "#pragma mark it's R\"x(",
            "#if A R\"(",
            "#pragma dependency <a/*b.h>",
            "#ifdef A u8R\"(",
            "#else R\"(",
            "#endif R\"(",
            "#undef A R\"(",
            "#line 1 R\"(",
            "#error use R\"(",
            "#  error R\"(",
            "#  /**/ error R\"(",
            "%: warning LR\"(",
            "#err\\\nor R\"(",
            "#error \"/*",
            "#error '/*",
            "#error don't /* a",
            "#if 1'000 R\"(",
            "# R\"(",
            "# 1 \"a/*.h\"",
            "#",
            "#unknown R\"(",
            "#defined R\"(",
        ] {
            for line_break in ["\n", "\r\n"] {
                let kept = format!("{line} API \\{line_break} API{line_break}");
                let source = format!("{line} API{line_break}API x;{line_break}API y;");
                assert_eq!(
                    marked(&source),
                    format!("{line} API{line_break}___ x;{line_break}___ y;"),
                    "{source:?}"
                );
                let continued = format!("{kept}API x;");
                assert_eq!(marked(&continued), format!("{kept}___ x;"), "{continued:?}");
                let guarded = format!("API{line_break}{line}{line_break}(x)");
                assert_eq!(marked(&guarded), guarded, "{guarded:?}");
            }
            let last = format!("{line} API");
            assert_eq!(marked(&last), last);
        }
    }

    #[test]
    fn a_comparison_is_not_a_header_name() {
        for word in [
            "dependency",
            "import",
            "include",
            "using",
            "embed",
            "include_alias",
        ] {
            let source = format!("#if {word} < 5 /*\nAPI a;\n*/\nAPI x;");
            let expected = format!("#if {word} < 5 /*\nAPI a;\n*/\n___ x;");
            assert_eq!(marked(&source), expected, "{source:?}");
        }
    }

    #[test]
    fn a_comment_takes_a_preprocessor_line_past_its_line_break() {
        assert_marked(&[
            (
                "#include <a> /* b\nAPI */ API\nAPI x;",
                "#include <a> /* b\nAPI */ API\n___ x;",
            ),
            (
                "#if a < b /* c\r\nAPI */ API\r\nAPI x;",
                "#if a < b /* c\r\nAPI */ API\r\n___ x;",
            ),
            ("#error a /*\n*/ API\nAPI x;", "#error a /*\n*/ API\n___ x;"),
            ("# /*\n*/ endif R\"(\nAPI x;", "# /*\n*/ endif R\"(\n___ x;"),
            (
                "#endif // a \\\n API\nAPI x;",
                "#endif // a \\\n API\n___ x;",
            ),
            (
                "#pragma a \"/*\" /* \"\n API */ API\nAPI x;",
                "#pragma a \"/*\" /* \"\n API */ API\n___ x;",
            ),
        ]);
    }

    #[test]
    fn a_raw_string_takes_a_define_past_its_line_break() {
        assert_marked(&[
            (
                "#define X R\"(\nAPI\n#API\n)\" API\nAPI x;",
                "#define X R\"(\nAPI\n#API\n)\" API\n___ x;",
            ),
            (
                "# /**/ define X u8R\"a(\r\nAPI )\" )a\" API \\\r\n API\r\nAPI x;",
                "# /**/ define X u8R\"a(\r\nAPI )\" )a\" API \\\r\n API\r\n___ x;",
            ),
            ("#define X 'a API\nAPI x;", "#define X 'a API\n___ x;"),
            (
                "#def\\\nine X R\"(\nAPI)\"\nAPI x;",
                "#def\\\nine X R\"(\nAPI)\"\n___ x;",
            ),
        ]);
        assert_untouched(&["#define X R\"(\nAPI"]);
    }

    #[test]
    fn code_in_every_branch_is_read() {
        assert_marked(&[(
            "#if A R\"(\nAPI a;\n#elif B /* c\nAPI */\nAPI b;\n#else it's\nAPI c;\n#endif \"d/*e\nAPI f;",
            "#if A R\"(\n___ a;\n#elif B /* c\nAPI */\n___ b;\n#else it's\n___ c;\n#endif \"d/*e\n___ f;",
        )]);
    }

    #[test]
    fn module_header_names_and_named_characters_are_left_alone() {
        assert_untouched(&["import <API>;", "int \\N{API};", "int \\N{API} = 1;"]);
    }

    #[test]
    fn a_name_with_arguments_is_left_alone() {
        assert_untouched(&[
            "API(x)",
            "API (x)",
            "API\n(x)",
            "API\r\n\t(x)",
            "API /* a */ (x)",
            "API // a\n(x)",
            "API\\\n(x)",
            "API\n#if X\n(x)\n#endif",
            "if API (x) {}",
        ]);
        assert_marked(&[
            ("API R (x)", "___ R (x)"),
            ("API x(y)", "___ x(y)"),
            ("(API x) (y)", "(___ x) (y)"),
        ]);
    }

    #[test]
    fn a_name_is_read_as_blank_space_directly_before_what_it_decorates() {
        assert_marked(&[
            ("class API X {};", "class ___ X {};"),
            ("class X API final {};", "class X ___ final {};"),
            ("struct API final final {};", "struct ___ final final {};"),
            (
                "template <class T> class API X {};",
                "template <class T> class ___ X {};",
            ),
            (
                "template <> class API X<int> {};",
                "template <> class ___ X<int> {};",
            ),
            ("API ~X();", "___ ~X();"),
            (
                "template API void g<int>(int);",
                "template ___ void g<int>(int);",
            ),
            (
                "API\n#if X\nint f();\n#endif",
                "___\n#if X\nint f();\n#endif",
            ),
            ("API\n#pragma a\nint f();", "___\n#pragma a\nint f();"),
            (
                "#if X\nint a;\n#endif\nAPI int f();",
                "#if X\nint a;\n#endif\n___ int f();",
            ),
            ("API [[a]] int x;", "___ [[a]] int x;"),
            ("f(API int x, API int y)", "f(___ int x, ___ int y)"),
            ("void f() API override;", "void f() ___ override;"),
            ("API R int f();", "___ _ int f();"),
            ("API R(x)", "___ R(x)"),
            ("public: API void f();", "public: ___ void f();"),
            ("} API void f();", "} ___ void f();"),
        ]);
    }

    #[test]
    fn a_name_before_the_star_of_a_pointer_to_a_function_is_read_as_blank_space() {
        assert_marked(&[
            (
                "typedef void (API *callback)(int);",
                "typedef void (___ *callback)(int);",
            ),
            (
                "void set(void (API R *callback)(int));",
                "void set(void (___ _ *callback)(int));",
            ),
            (
                "using F = void (API *)(int);",
                "using F = void (___ *)(int);",
            ),
            (
                "void (API **callbacks)(int);",
                "void (___ **callbacks)(int);",
            ),
            (
                "void (API * const volatile callback)(int);",
                "void (___ * const volatile callback)(int);",
            ),
            (
                "void (API *table[COUNT + 1])(int);",
                "void (___ *table[COUNT + 1])(int);",
            ),
            ("void (API *table[])(int);", "void (___ *table[])(int);"),
            (
                "std::vector<int> (API *make)(int);",
                "std::vector<int> (___ *make)(int);",
            ),
        ]);
        assert_untouched(&[
            "x = (API * y)(z);",
            "return (API * y)(z);",
            "g((API * y)(z));",
            "x = (API * y);",
            "x = (API * y)[0];",
            "x = (API) * (y);",
            "x = (API * y[f(0)])(z);",
            "x = (API * y[0];",
            "void (API &f)(int);",
            "void (*API)(int);",
        ]);
    }

    #[test]
    fn calling_conventions_are_built_in() {
        let built_in = IgnoredMacros::default();
        let read = |source: &str| ignored_macro_uses(source, built_in.names()).len();
        assert_eq!(read("VOID NTAPI pass_on(PVOID value) {}"), 1);
        assert_eq!(read("VKAPI_ATTR VkBool32 VKAPI_CALL f(int s);"), 2);
        assert_eq!(read("typedef LRESULT (CALLBACK *WNDPROC)(HWND);"), 1);
        assert_eq!(read("struct S { int __stdcall f(int); };"), 1);
        assert_eq!(read("int MY_WINAPI f();"), 0);
    }

    #[test]
    fn a_name_that_is_part_of_an_expression_or_a_list_is_left_alone() {
        assert_untouched(&[
            "void f() API;",
            "void f() const API {}",
            "X() API : a(1) {}",
            "[]() API {}",
            "catch (...) API {}",
            "{ API }",
            "{ API; }",
            "{API}",
            "int x; API",
            "if (a > (int) API) {}",
            "x = (int)(unsigned) API;",
            "if (x) (void) API;",
            "if (a and (bool) API) {}",
            "b = not (bool) API;",
            "new (p) API;",
            "x = sizeof(int) API;",
            "(void) send(Options{API});",
            "(void) std::max({API});",
            "if (x) API = 3;",
            "while (x) API, y();",
            "p = &X::operator+; (void) API;",
            "int const API = 3;",
            "template class API std::vector<int>;",
            "extern template struct API X<int>;",
            "extern template API void g(int);",
            "class\n#ifdef X\nAPI\n#endif\nFoo {};",
            "#if X\nAPI\n#else\nint f();\n#endif",
            "#if X\nAPI\n#elif Y\nint f();\n#endif",
            "#if X\nAPI\n#elifdef Y\nint f();\n#endif",
            "#if X\nAPI\n# /**/ end\\\nif\nint f();",
            "struct API final {};",
            "struct API final : B {};",
            "if (x) API; else y();",
            "if (x) API else y();",
            "do API while (x);",
            "template <class T> requires API void f();",
            "template <class T> requires A && API void f();",
            "template <class T> requires (!API) void f();",
            "operator API const&();",
            "x = !API y;",
            "return API x;",
            "API R;",
            "f(API)",
            "f(API, x)",
            "f(x, API)",
            "f(API R)",
            "f(API [] {})",
            "(API) (x)",
            "class __declspec(API) X {};",
            "class __attribute__((API)) X {};",
            "class [[API]] X {};",
            "class [[nodiscard, API]] X {};",
            "class [[gnu::API]] X {};",
            "class [[using gnu: API]] X {};",
            "Foo<int, API> x;",
            "Foo<API> x;",
            "std::pair{API, 1}",
            "int x[] = {API, 1};",
            "enum { A, API, B };",
            "enum { A API, B };",
            "int x = API;",
            "int x = API, y;",
            "g(a | API)",
            "case API: break;",
            "return API;",
            "a[API]",
            "API{}",
            "API::h",
            "ns::API x;",
            "a/API",
            "a and API and b",
            "if (a && API and b) {}",
            "x = (int) API;",
            "return (int) API;",
            "g((int) API);",
            "(void) API;",
            "for (; API; ) {}",
            "\"a\" API \"b\"",
            "g(a, [] {\n#if A\n x(); }\n#else\n y(); }\n#endif\n, API);",
            "g(\n#if A\nAPI\n#else\n1\n#endif\n)",
        ]);
    }

    #[test]
    fn a_name_split_by_a_line_splice_is_left_alone() {
        assert_untouched(&["A\\\nPI x;", "API\\\nX y;", "X\\\nAPI y;", "X\\\r\nAPI y;"]);
        assert_marked(&[
            ("x;\\\nAPI y;", "x;\\\n___ y;"),
            ("API\\\n x;", "___\\\n x;"),
        ]);
    }

    #[test]
    fn scanning_takes_time_in_proportion_to_the_text() {
        let pieces = [
            "API\n",
            "API /* a */\n",
            "R\"",
            "R\"x",
            "R\"x(",
            "\"",
            "'",
            "\\\n",
            "/\\\r\n",
            "/*",
            "1'",
            "1.",
            "#",
            "API\\\n",
            "API #",
            "\u{e9}",
            "*",
            "\n#",
            "#error R\"(\n",
            "#error /",
            "#if R\"(\n",
            "#define R\"(\n",
            "#include <a\n",
            "#if __has_include(<a\n",
            "\\u{a",
            "# /**/ ",
            "__has_include(<a ",
            "__has_include(",
            "include <a>, ",
            "f(",
            "API, ",
            "(API ",
            "API}",
            "{",
            "R\"(a)\" ",
        ];
        for (prefix, piece) in ["", "#if ", "#define "]
            .into_iter()
            .flat_map(|prefix| pieces.map(|piece| (prefix, piece)))
        {
            let source = format!("{prefix}{}", piece.repeat(300_000 / piece.len()));
            let start = Instant::now();
            let uses = ignored_macro_uses(&source, macros().names());
            let elapsed = start.elapsed();
            assert!(
                elapsed < Duration::from_secs(10),
                "{prefix:?} {piece:?}: {} uses in {elapsed:?}",
                uses.len()
            );
        }
    }

    #[test]
    fn a_long_preprocessor_line_takes_time_in_proportion_to_its_length() {
        let source = format!("#if {}", "R\"(a)\" ".repeat(700_000));
        let start = Instant::now();
        assert!(ignored_macro_uses(&source, macros().names()).is_empty());
        assert!(start.elapsed() < Duration::from_secs(20));
    }
}
