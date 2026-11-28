//! Token streams of code fragments, what clone detection compares: the fragment's tokens in source order without
//! comments, each with its exact text and its normalized form (names and literals replaced by what they are).

use crate::{Language, Placeholder, TokenRole};
use tree_sitter::Node;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: &'a str,
    pub text: &'a str,
    pub placeholder: Option<Placeholder>,
}

impl<'a> Token<'a> {
    pub fn normalized(&self) -> &'a str {
        match self.placeholder {
            Some(placeholder) => placeholder.as_str(),
            None => self.text,
        }
    }
}

/// The tokens of `fragment` (a node of a tree parsed from `source`) in source order. Comments and what the
/// language's [`Syntax::token_role`](crate::Syntax::token_role) ignores are left out; a literal is one token even
/// where the grammar splits it (`"a\n"` has quote, content and escape leaves).
pub fn tokens<'a>(language: &dyn Language, fragment: Node<'a>, source: &'a str) -> Vec<Token<'a>> {
    let syntax = language.syntax();
    let mut tokens = Vec::new();
    let mut cursor = fragment.walk();
    let mut stack = vec![(fragment, None, None)];
    while let Some((node, parent, inherited)) = stack.pop() {
        if node.is_missing() || language.is_comment(node) {
            continue;
        }
        let token = |placeholder| Token {
            kind: node.kind(),
            text: source.get(node.byte_range()).unwrap_or_default(),
            placeholder,
        };
        let role = inherited.or_else(|| syntax.token_role(node, parent));
        match role {
            Some(TokenRole::Ignored) => {}
            Some(TokenRole::Normalized(placeholder)) => tokens.push(token(Some(placeholder))),
            _ if node.child_count() == 0 && !node.byte_range().is_empty() => {
                tokens.push(token(None));
            }
            role => {
                let start = stack.len();
                stack.extend(
                    node.children(&mut cursor)
                        .map(|child| (child, Some(node), role)),
                );
                stack[start..].reverse();
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust, parse_source};

    fn streams(language: &dyn Language, source: &str) -> (Vec<String>, Vec<String>) {
        let file = parse_source(language, "sample".into(), source.to_string()).unwrap();
        let tokens = tokens(language, file.tree().root_node(), file.source());
        let exact = tokens
            .iter()
            .map(|token| format!("{}:{}", token.kind, token.text))
            .collect();
        let normalized = tokens
            .iter()
            .map(|token| token.normalized().to_string())
            .collect();
        (exact, normalized)
    }

    fn normalized(language: &dyn Language, source: &str) -> String {
        streams(language, source).1.join(" ")
    }

    #[test]
    fn exact_tokens_are_kind_and_text_without_comments() {
        let (exact, _) = streams(&Rust, "let a = b; // note\n/* more */ a += 1;");
        let expected = [
            "let:let",
            "identifier:a",
            "=:=",
            "identifier:b",
            ";:;",
            "identifier:a",
            "+=:+=",
            "integer_literal:1",
            ";:;",
        ];
        assert_eq!(exact, expected);
    }

    #[test]
    fn rust_names_become_id_and_primitive_types_and_keywords_stay() {
        assert_eq!(
            normalized(&Rust, "fn f(x: u32) -> Vec<str> { self.len }"),
            "fn ID ( ID : u32 ) -> ID < str > { self . ID }"
        );
        assert_eq!(
            normalized(&Rust, "let P { x, .. } = P { x, y: 1 };"),
            "let ID { ID , .. } = ID { ID , ID : INT } ;"
        );
    }

    #[test]
    fn rust_literals_become_their_kind_and_booleans_stay() {
        assert_eq!(
            normalized(
                &Rust,
                r##"f("a\n", r#"raw"#, b"b", 'c', b'd', 7u8, 1.5, true, false);"##
            ),
            "ID ( STR , STR , STR , CHR , CHR , INT , FLT , true , false ) ;"
        );
    }

    #[test]
    fn rust_lifetimes_become_lt() {
        assert_eq!(
            normalized(&Rust, "fn f<'a>(x: &'a str) -> &'static str {}"),
            "fn ID < LT > ( ID : & LT str ) -> & LT str { }"
        );
    }

    #[test]
    fn rust_macro_names_stay_and_their_arguments_are_normalized() {
        assert_eq!(
            normalized(
                &Rust,
                r#"println!("{}", x + 1); std::assert!(u32::MAX > y);"#
            ),
            "println ! ( STR , ID + INT ) ; std :: assert ! ( u32 :: ID > ID ) ;"
        );
        assert_eq!(
            normalized(&Rust, "assert!(matches!(x, Some(_)));"),
            "assert ! ( matches ! ( ID , ID ( _ ) ) ) ;"
        );
    }

    #[test]
    fn rust_labels_and_macro_variables_are_normalized_like_lifetimes_and_names() {
        assert_eq!(
            normalized(&Rust, "'outer: loop { break 'outer; }"),
            "LT : loop { break LT ; }"
        );
        assert_eq!(
            normalized(&Rust, "macro_rules! m { ($a:expr) => { $a + 1 }; }"),
            normalized(&Rust, "macro_rules! m { ($b:expr) => { $b + 1 }; }")
        );
    }

    #[test]
    fn a_macro_path_is_kept_token_by_token_whatever_its_layout() {
        assert_eq!(
            streams(&Rust, "std :: assert!(x);"),
            streams(&Rust, "std::assert!(x);")
        );
    }

    #[test]
    fn a_literal_is_one_exact_token_with_its_prefix() {
        let (exact, _) = streams(&Rust, r#"f(b"x");"#);
        assert_eq!(
            exact,
            [
                "identifier:f",
                "(:(",
                r#"string_literal:b"x""#,
                "):)",
                ";:;"
            ]
        );
        let (exact, _) = streams(&Cpp, r#"s = u8"x";"#);
        assert_eq!(
            exact,
            ["identifier:s", "=:=", r#"string_literal:u8"x""#, ";:;"]
        );
    }

    #[test]
    fn cpp_names_and_literals_are_normalized_by_kind() {
        assert_eq!(
            normalized(
                &Cpp,
                "void f() { std::size_t n = s.size(); lbl: goto lbl; g(1, 2.5, \"a\", 'c', R\"(r)\"); }"
            ),
            "void ID ( ) { ID :: ID ID = ID . ID ( ) ; ID : goto ID ; ID ( NUM , NUM , STR , CHR , STR ) ; }"
        );
    }

    #[test]
    fn a_cpp_string_split_over_several_literals_is_one_string() {
        assert_eq!(
            normalized(&Cpp, "s = \"a\"\n    \"b\";"),
            normalized(&Cpp, "s = \"ab\";")
        );
    }

    #[test]
    fn a_cpp_user_defined_literal_keeps_its_suffix() {
        assert_eq!(
            normalized(&Cpp, "d = 1_km + \"s\"s;"),
            "ID = NUM _km + STR s ;"
        );
    }

    #[test]
    fn cpp_keywords_primitive_types_and_constants_stay() {
        assert_eq!(
            normalized(
                &Cpp,
                "unsigned long f(bool b) { auto p = this; return b ? nullptr : true || false; }"
            ),
            "unsigned long ID ( bool ID ) { auto ID = this ; return ID ? nullptr : true || false ; }"
        );
    }

    #[test]
    fn cpp_preprocessor_lines_are_not_tokens_but_the_code_between_them_is() {
        let source = "void f() {\n#if A\n  g(1);\n#elif B\n  g(2);\n#else\n  g(3);\n#endif\n#ifdef C\n  h();\n#endif\n#define X 1\n}\n";
        assert_eq!(
            normalized(&Cpp, source),
            "void ID ( ) { ID ( NUM ) ; ID ( NUM ) ; ID ( NUM ) ; ID ( ) ; }"
        );
        assert_eq!(
            normalized(&Cpp, "enum E { A,\n#if X\n B,\n#endif\n C };"),
            "enum ID { ID , ID , ID } ;"
        );
    }

    #[test]
    fn renaming_every_name_consistently_keeps_the_normalized_stream() {
        let original =
            "fn sum(xs: &[i64]) -> i64 { let mut total = 0; for x in xs { total += x; } total }";
        let renamed =
            "fn add(vs: &[i64]) -> i64 { let mut acc = 0; for v in vs { acc += v; } acc }";
        assert_eq!(normalized(&Rust, original), normalized(&Rust, renamed));
        assert_ne!(streams(&Rust, original).0, streams(&Rust, renamed).0);
    }
}
