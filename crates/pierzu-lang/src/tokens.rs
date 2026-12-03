//! Token streams of code fragments, what clone detection compares: the fragment's tokens in source order without
//! comments, each with its exact text and its normalized form (names and literals replaced by what they are).

use crate::walk::descendants;
use crate::{Language, Placeholder, TokenRole};
use pierzu_core::ParsedFile;
use std::borrow::Cow;
use std::collections::HashSet;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: &'a str,
    /// Owned only for a literal written in several parts, whose layout and comments are left out.
    pub text: Cow<'a, str>,
    /// Byte offset of the token's start in the source.
    pub start: usize,
    pub placeholder: Option<Placeholder>,
}

/// Which form of the tokens clones are compared by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// `kind:text`.
    Exact,
    /// Names and literals replaced by their placeholder, other tokens `kind:text`.
    Normalized,
}

impl Token<'_> {
    pub fn normalized(&self) -> &str {
        match self.placeholder {
            Some(placeholder) => placeholder.as_str(),
            None => &self.text,
        }
    }

    /// The token as `stream` reads it, in parts written one after the other. A placeholder has no `:`, so it
    /// never reads like a token as written.
    pub fn parts(&self, stream: Stream) -> [&str; 3] {
        match self.placeholder {
            Some(placeholder) if stream == Stream::Normalized => [placeholder.as_str(), "", ""],
            _ => [self.kind, ":", &self.text],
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
        let token = |text, placeholder| Token {
            kind: node.kind(),
            text,
            start: node.start_byte(),
            placeholder,
        };
        let role = inherited.or_else(|| syntax.token_role(node, parent));
        match role {
            Some(TokenRole::Ignored) => {}
            Some(TokenRole::Normalized(placeholder)) => {
                tokens.push(token(
                    literal_text(language, node, source),
                    Some(placeholder),
                ));
            }
            _ if node.child_count() == 0 && !node.byte_range().is_empty() => {
                tokens.push(token(Cow::Borrowed(text(node, source)), None));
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

/// The tokens of the whole file, the code that is blank for the parser included, as it is written.
pub fn file_tokens<'a>(language: &dyn Language, file: &'a ParsedFile) -> Vec<Token<'a>> {
    let mut tokens = tokens(language, file.tree().root_node(), file.source());
    let blanked = file.blanked_code();
    if !blanked.is_empty() {
        tokens.extend(blanked.iter().map(|code| Token {
            kind: "blanked",
            text: Cow::Borrowed(&code.text),
            start: code.start,
            placeholder: None,
        }));
        tokens.sort_by_key(|token| token.start);
    }
    tokens
}

/// Where the names that a copy of `function` can rename and still do the same work start, the byte offsets of their
/// tokens: each use of a name that it gives to a parameter or a local, each type name, each use of a type parameter of
/// it or of the class, `impl` or trait around it, and the calls of `function` itself. `own_path` is its qualified name
/// split at `::`, `source` the file's text.
pub fn renamable_name_starts(
    language: &dyn Language,
    function: Node,
    own_path: &[&str],
    source: &str,
) -> HashSet<usize> {
    let syntax = language.syntax();
    let (mut local_kinds, mut locals) = (HashSet::new(), HashSet::new());
    let mut called = HashSet::new();
    let mut own_calls = HashSet::new();
    let mut leaves = Vec::new();
    for node in descendants(function) {
        if syntax.declares_local(node, source) {
            local_kinds.insert(node.kind());
            locals.insert(text(node, source));
        }
        if let Some(name) = syntax.called_name(node) {
            match syntax.is_recursive_call(function, own_path, node, source) {
                true => own_calls.insert(name.start_byte()),
                false => called.insert(name.start_byte()),
            };
        }
        if node.child_count() == 0 {
            leaves.push(node);
        }
    }
    let type_parameters: HashSet<&str> = std::iter::successors(Some(function), Node::parent)
        .flat_map(|node| syntax.declared_type_parameters(node))
        .map(|name| text(name, source))
        .collect();
    let is_local_use = |leaf: &Node| {
        local_kinds.contains(leaf.kind())
            && !called.contains(&leaf.start_byte())
            && locals.contains(text(*leaf, source))
    };
    let is_type_parameter_use = |leaf: &Node| {
        type_parameters.contains(text(*leaf, source)) && syntax.may_use_type_parameter(*leaf)
    };
    let uses = leaves.iter().filter(|leaf| {
        is_local_use(leaf) || syntax.is_type_name(**leaf) || is_type_parameter_use(leaf)
    });
    uses.map(Node::start_byte).chain(own_calls).collect()
}

fn text<'a>(node: Node, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}

/// The text of a name or literal without what lies between its parts: C++ `"a"\n  /* c */ "b"` reads `"a""b"`,
/// like `"a" "b"`.
fn literal_text<'a>(language: &dyn Language, literal: Node, source: &'a str) -> Cow<'a, str> {
    let mut cursor = literal.walk();
    let parts: Vec<Node> = literal.children(&mut cursor).collect();
    let contiguous = parts
        .windows(2)
        .all(|pair| pair[0].end_byte() == pair[1].start_byte());
    if contiguous && !parts.iter().any(|&part| language.is_comment(part)) {
        return Cow::Borrowed(text(literal, source));
    }
    parts
        .into_iter()
        .filter(|&part| !language.is_comment(part))
        .map(|part| text(part, source))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cpp, Rust, parse_source};

    fn sorted_renamable_starts(language: &dyn Language, source: &str) -> Vec<usize> {
        let file = parse_source(language, "sample".into(), source.to_string()).unwrap();
        let is_function =
            |node: &Node| matches!(node.kind(), "function_item" | "function_definition");
        let function = descendants(file.tree().root_node())
            .find(is_function)
            .unwrap();
        let mut starts: Vec<usize> = renamable_name_starts(language, function, &["f"], source)
            .into_iter()
            .collect();
        starts.sort_unstable();
        starts
    }

    fn distinct_renamable_names(language: &dyn Language, source: &str) -> Vec<String> {
        let word = |start: usize| {
            source[start..]
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap()
                .to_owned()
        };
        let mut seen = HashSet::new();
        let names = sorted_renamable_starts(language, source)
            .into_iter()
            .map(word);
        names.filter(|name| seen.insert(name.clone())).collect()
    }

    #[test]
    fn rust_parameters_locals_own_calls_and_types_are_renamable() {
        let source = "fn f(a: u32, (b, c): (u8, u8), S { x, y: z }: S, mut w: &mut u8) {
            let mut d = a; let (e, ref g) = h; for i in j {} let k = |l, m: u8| l + m;
            if let Some(n) = o {} match p { Some(q) => {}, None => {}, Color::Red => {}, r @ 1..=2 if r > s => {} }
            while let Ok(t) = u {} x.y(); f(z); other(w);
        }";
        assert_eq!(
            distinct_renamable_names(&Rust, source),
            [
                "a", "b", "c", "S", "x", "z", "w", "d", "e", "g", "i", "k", "l", "m", "n", "q",
                "r", "t", "f"
            ]
        );
    }

    #[test]
    fn fields_and_calls_named_like_a_local_are_not_renamable() {
        let rust = "fn f(&self, S { pos }: S) -> u32 { let width = self.width(); let len = len(); \
                    width * len + S { width }.width + pos - 1 }";
        let at = |source: &str, part: &str| source.find(part).unwrap();
        let rust_uses = [
            "S { pos",
            "pos }",
            "S) ->",
            "width = ",
            "len = ",
            "width * ",
            "len + ",
            "S { width",
            "width }",
            "pos - ",
        ]
        .map(|part| at(rust, part));
        assert_eq!(sorted_renamable_starts(&Rust, rust), rust_uses);
        let cpp = "void f(Point& p, int x) { void helper(int); helper(x); p.x = x; }";
        let cpp_uses = ["Point", "p, ", "x) {", "x);", "p.x", "x; }"].map(|part| at(cpp, part));
        assert_eq!(
            sorted_renamable_starts(&Cpp, cpp),
            cpp_uses,
            "not the field `x` nor the declared `helper`"
        );
    }

    #[test]
    fn cpp_parameters_locals_own_calls_and_types_are_renamable() {
        let source = "int f(int a, const std::vector<int>& b, int* c, int d[N], int (*e)(int)) {
            int g = 0, *h = nullptr; auto& [i, j] = pair; for (int k : b) {} for (int l = 0; l < M; ++l) {}
            auto m = [&](int n) { return n; }; try {} catch (const std::exception& o) {} if (int p = 1) {}
            switch (x) { case Color::Red: return f(a); } Foo q(1), r{W}; s.t = u; return other(g);
        }";
        assert_eq!(
            distinct_renamable_names(&Cpp, source),
            [
                "a",
                "vector",
                "b",
                "c",
                "d",
                "e",
                "g",
                "h",
                "i",
                "j",
                "k",
                "l",
                "m",
                "n",
                "exception",
                "o",
                "p",
                "f",
                "Foo",
                "q",
                "r"
            ]
        );
    }

    #[test]
    fn rust_type_parameters_of_the_function_and_its_impl_are_renamable() {
        let source = "impl<'a, L: Clone, R> Either<L, R> {
            fn f<V: Default>(self, key: L) -> V where V: Copy {
                let k: L = key; let all: Vec<V> = Vec::new(); Clone::clone(&k);
                match self { Either::L(l) => {} _ => {} } V::default()
            }
        }";
        assert_eq!(
            distinct_renamable_names(&Rust, source),
            ["V", "Default", "key", "L", "Copy", "k", "all", "Vec", "l"]
        );
        let starts = sorted_renamable_starts(&Rust, source);
        assert!(starts.contains(&source.find("V::default").unwrap()));
        let variant = source.find("L(l)").unwrap();
        assert!(
            !starts.contains(&variant),
            "the variant `L` is not the type parameter"
        );
    }

    #[test]
    fn rust_variants_of_struct_patterns_and_expressions_are_not_renamable() {
        let source = "fn f(e: Event) -> Action {
            match e { Event::Key { code } => Action::Press { code }, Key { x } => Point { x } }
        }";
        assert_eq!(
            distinct_renamable_names(&Rust, source),
            ["e", "Event", "Action", "code", "Key", "x", "Point"]
        );
        let starts = sorted_renamable_starts(&Rust, source);
        let variants = ["Key {", "Press {"].map(|variant| source.find(variant).unwrap());
        assert!(variants.iter().all(|variant| !starts.contains(variant)));
    }

    #[test]
    fn cpp_template_type_parameters_of_the_function_and_its_class_are_renamable() {
        let source = "template <typename K>
        class Store {
            template <typename V, class... P, typename D = int>
            V f(K key) { K k = key; std::vector<V> all; std::tuple<P...> rest; V::make(); D d{}; return V(k); }
        };";
        assert_eq!(
            distinct_renamable_names(&Cpp, source),
            [
                "V", "K", "key", "k", "vector", "all", "tuple", "P", "rest", "D", "d"
            ]
        );
        let starts = sorted_renamable_starts(&Cpp, source);
        let value_uses = ["V::make", "V(k)"].map(|part| source.find(part).unwrap());
        assert!(value_uses.iter().all(|start| starts.contains(start)));
    }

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
    fn the_layout_and_comments_between_cpp_string_parts_are_not_part_of_the_exact_text() {
        assert_eq!(
            streams(&Cpp, "s = \"a\"\n    /* c */ \"b\";").0,
            streams(&Cpp, "s = \"a\" \"b\";").0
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
