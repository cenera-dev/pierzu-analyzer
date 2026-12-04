//! Code nested as deep as the safety limit allows goes through every step of an analysis on a thread with the default
//! stack, and code nested deeper is not analyzed.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{
    AnalyzedFile, ComparedCode, FileTests, ParsedFile, Registry, RepoPath, became_test_code,
    compare, run_metrics_with_base, weakened_tests,
};
use pierzu_lang::{
    Language, Limit, Limits, ParseError, ParseSettings, language_for_path, parse_source_with,
};
use pierzu_metrics::block_counts;
use std::collections::HashSet;

/// `before`, then `open` and `close` around `inner` `levels` times, then `after`.
struct Shape {
    file: &'static str,
    before: &'static str,
    open: &'static str,
    inner: &'static str,
    close: &'static str,
    after: &'static str,
}

impl Shape {
    fn source(&self, levels: usize) -> String {
        let (open, close) = (self.open.repeat(levels), self.close.repeat(levels));
        format!("{}{open}{}{close}{}", self.before, self.inner, self.after)
    }
}

const fn shape(
    file: &'static str,
    [before, open, inner, close, after]: [&'static str; 5],
) -> Shape {
    Shape {
        file,
        before,
        open,
        inner,
        close,
        after,
    }
}

const SHAPES: [Shape; 31] = [
    shape(
        "ifs.rs",
        ["fn f(a: bool) {\n", "if a {\n", "g();\n", "}\n", "}\n"],
    ),
    shape(
        "else_ifs.rs",
        [
            "fn f(a: i32) {\n",
            "if a == 1 { g(); } else ",
            "{ h(); }",
            "",
            "\n}\n",
        ],
    ),
    shape(
        "closures.rs",
        ["fn f() { let _ = ", "|| ", "1", "", "; }\n"],
    ),
    shape("references.rs", ["impl ", "&", "T", "", " { fn f() {} }\n"]),
    shape(
        "paths.rs",
        ["impl ", "a::", "T", "", " { fn f() { g(); } }\n"],
    ),
    shape("calls.rs", ["fn f() { ", "a::", "g()", "", "; }\n"]),
    shape("generics.rs", ["impl ", "A<", "T", ">", " { fn f() {} }\n"]),
    shape(
        "parentheses.rs",
        ["fn f() -> i32 { ", "(", "1", ")", " }\n"],
    ),
    shape(
        "sums.rs",
        ["fn f(a: i32) -> i32 { a", " + a", "", "", " }\n"],
    ),
    shape("methods.rs", ["fn f(a: A) { a", ".b()", "", "", "; }\n"]),
    shape(
        "modules.rs",
        ["", "mod a {\n", "fn f() { g(); }\n", "}\n", ""],
    ),
    shape("blocks.rs", ["fn f() {\n", "{\n", "g();\n", "}\n", "}\n"]),
    shape("tuples.rs", ["fn f(x: ", "(", "T", ",)", ") {}\n"]),
    shape("macros.rs", ["fn f() { ", "g!(", "1", ")", "; }\n"]),
    shape(
        "matches.rs",
        ["fn f(a: i32) { ", "match a { _ => ", "g()", " }", " }\n"],
    ),
    shape(
        "test_paths.rs",
        [
            "#[cfg(test)]\nmod tests {\n#[test]\nfn t() { ",
            "a::",
            "g()",
            "",
            "; }\n}\n",
        ],
    ),
    shape(
        "assertions.rs",
        [
            "#[test]
fn t() { assert_eq!(x, ",
            "(",
            "1",
            ")",
            "); }
",
        ],
    ),
    shape(
        "ifs.cpp",
        [
            "int f(int a) {\n",
            "if (a) {\n",
            "g();\n",
            "}\n",
            "return 0;\n}\n",
        ],
    ),
    shape(
        "else_ifs.cpp",
        [
            "void f(int a) {\n",
            "if (a == 1) { g(); } else ",
            "{ h(); }",
            "",
            "\n}\n",
        ],
    ),
    shape(
        "lambdas.cpp",
        ["auto f = ", "[]() { return ", "1", "; }", ";\n"],
    ),
    shape(
        "qualified.cpp",
        ["int ", "a::", "f() { return g(); }\n", "", ""],
    ),
    shape("templates.cpp", ["", "A<", "int", ">", " x;\n"]),
    shape(
        "namespaces.cpp",
        ["", "namespace a {\n", "void f() { g(); }\n", "}\n", ""],
    ),
    shape("classes.cpp", ["", "struct S { ", "int x; ", "};", "\n"]),
    shape(
        "parentheses.cpp",
        ["int f() { return ", "(", "1", ")", "; }\n"],
    ),
    shape("calls.cpp", ["int f() { return ", "g(", "1", ")", "; }\n"]),
    shape(
        "parameters.cpp",
        ["void f(", "A<", "int", ">", " x) { g(); }\n"],
    ),
    shape("initializers.cpp", ["int x[1] = ", "{", "1", "}", ";\n"]),
    shape(
        "streams.cpp",
        ["void f() { std::cout", " << a", "", "", "; }\n"],
    ),
    shape(
        "conditionals.cpp",
        ["int f(int a) { return ", "a ? 1 : ", "0", "", "; }\n"],
    ),
    shape(
        "assertions.cpp",
        [
            "TEST(A, B) { EXPECT_EQ(x, ",
            "(",
            "1",
            ")",
            "); }
",
        ],
    ),
];

fn parse(shape: &Shape, levels: usize) -> Result<ParsedFile, ParseError> {
    let language = language_for_path(shape.file.as_ref()).unwrap();
    let settings = ParseSettings::default();
    parse_source_with(language, shape.file.into(), shape.source(levels), &settings)
}

fn is_too_deep(result: &Result<ParsedFile, ParseError>) -> bool {
    matches!(
        result,
        Err(ParseError::OverLimit {
            limit: Limit::Nesting(_),
            ..
        })
    )
}

/// The most levels of `shape` that are not over the nesting limit, and that file parsed.
fn deepest_allowed(shape: &Shape) -> (usize, ParsedFile) {
    let (mut allowed, mut over) = (1, Limits::default().deepest_nesting);
    while over - allowed > 1 {
        let middle = usize::midpoint(allowed, over);
        match is_too_deep(&parse(shape, middle)) {
            true => over = middle,
            false => allowed = middle,
        }
    }
    (allowed, parse(shape, allowed).unwrap())
}

/// What a check and a comparison do with a file: as new code, and as code that the change keeps.
fn analyze_and_compare(language: &dyn Language, file: &AnalyzedFile) {
    let mut registry = Registry::new();
    for metric in pierzu_metrics::all() {
        registry.register(metric);
    }
    let files = std::slice::from_ref(file);
    run_metrics_with_base(&registry, files, Some(&[]));
    let findings = run_metrics_with_base(&registry, files, Some(files));
    let blocks = block_counts(files);
    let code = ComparedCode {
        files,
        findings: &findings,
        blocks: &blocks,
    };
    let nothing = ComparedCode {
        files: &[],
        findings: &[],
        blocks: &block_counts(&[]),
    };
    compare(&nothing, &code);
    compare(&code, &code);
    became_test_code(files, files, |_, _| true);
    let tests = [FileTests {
        file: file.path().clone(),
        tests: language.test_assertions(file.parsed(), &[]),
    }];
    weakened_tests([&tests, &tests], &HashSet::new(), || true);
}

/// What Windows gives the main thread of a program: half the default stack of the other threads.
const SMALLEST_STACK: usize = 1024 * 1024;

#[test]
fn code_as_deep_as_the_limit_is_analyzed_on_the_smallest_stack() {
    let thread = std::thread::Builder::new().stack_size(SMALLEST_STACK);
    let analyze_every_shape = || {
        let analyzed = SHAPES.iter().map(|shape| {
            let (levels, parsed) = deepest_allowed(shape);
            let language = language_for_path(shape.file.as_ref()).unwrap();
            let file = language.analyze(RepoPath::new(shape.file).unwrap(), parsed);
            analyze_and_compare(language, &file);
            (shape.file, levels)
        });
        analyzed.collect::<Vec<_>>()
    };
    let analyzed = thread.spawn(analyze_every_shape).unwrap().join().unwrap();
    for (file, levels) in analyzed {
        assert!(levels > 100, "{file}: only {levels} levels");
    }
}

#[test]
fn code_nested_a_thousand_times_is_not_analyzed() {
    for shape in &SHAPES {
        let message = parse(shape, 1000).unwrap_err().to_string();
        let expected = format!(
            "{}: nested more than 1,000 levels deep, not analyzed",
            shape.file
        );
        assert_eq!(message, expected);
    }
}
