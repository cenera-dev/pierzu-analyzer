//! The comparison with what the real languages and metrics give.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{
    AnalyzedFile, BlockCounts, ComparedCode, Finding, Registry, RepoPath, compare, run_metrics,
};
use pierzu_lang::{language_for_path, parse_source};
use pierzu_metrics::block_counts;
use std::path::Path;

struct Project {
    files: Vec<AnalyzedFile>,
    findings: Vec<Finding>,
    blocks: BlockCounts,
}

impl Project {
    fn new(files: &[(&str, &str)]) -> Self {
        let mut files: Vec<AnalyzedFile> = files
            .iter()
            .map(|(path, source)| {
                let language = language_for_path(Path::new(path)).unwrap();
                let parsed = parse_source(language, path.into(), (*source).to_owned()).unwrap();
                language.analyze(RepoPath::new(path).unwrap(), parsed)
            })
            .collect();
        files.sort_by(|a, b| a.path().cmp(b.path()));
        let mut registry = Registry::new();
        for metric in pierzu_metrics::all() {
            registry.register(metric);
        }
        Self {
            findings: run_metrics(&registry, &files),
            blocks: block_counts(&files),
            files,
        }
    }

    fn analysis(&self) -> ComparedCode<'_> {
        ComparedCode {
            files: &self.files,
            findings: &self.findings,
            blocks: &self.blocks,
        }
    }
}

/// `file metric status value severity`
fn reported(base: &[(&str, &str)], change: &[(&str, &str)]) -> Vec<String> {
    let (base, change) = (Project::new(base), Project::new(change));
    let first = compare(&base.analysis(), &change.analysis());
    for _ in 0..20 {
        let again = compare(&base.analysis(), &change.analysis());
        assert!(again == first, "each hash map has an order of its own");
    }
    first
        .iter()
        .map(|regression| {
            let finding = regression.finding();
            format!(
                "{} {} {:?} {} {:?}",
                finding.file(),
                finding.metric(),
                regression.status(),
                finding.value(),
                finding.severity()
            )
        })
        .collect()
}

#[track_caller]
fn check(path: &str, base: &str, change: &str, expected: &[&str]) {
    assert_eq!(reported(&[(path, base)], &[(path, change)]), expected);
}

/// `branches` + 1 is its cyclomatic complexity; it nests nothing.
fn body(branches: u32, name: &str) -> String {
    let lines = (0..branches).map(|n| format!("    if ({name} > {n}) {{ go{n}(); }}\n"));
    format!("{{\n{}}}\n", lines.collect::<String>())
}

fn block(name: &str) -> String {
    format!(
        "{{\n    let mut {name} = 0;\n    for value in values {{\n        if *value > 10 {{\n            {name} += value * 2;\n        \
         }} else {{\n            {name} += value * 3;\n        }}\n        report({name}, *value);\n    }}\n    finish({name});\n    \
         check({name}, values);\n}}\n"
    )
}

fn function(name: &str, block: &str) -> String {
    format!("fn {name}(values: &[i32]) {block}")
}

/// A block that is no copy of `block`.
fn other_block() -> String {
    block("total").replace(
        "for value in values",
        "while let Some(value) = values.next()",
    )
}

#[test]
fn the_most_serious_of_the_new_matches_is_reported() {
    let base = "pub fn f(x: i32) -> u8 { x as u8 }\n";
    let change = "pub fn f(y: i32) -> u8 { let b = y as u8; g(std::mem::transmute(b)) }\n";
    check("a.rs", base, change, &["a.rs unsafe_code New 1 Error"]);
    let base = "#[allow(dead_code)]\nfn f() {}\nfn g() {}\n";
    let change = "#[allow(non_camel_case_types)]\nfn f() {}\n#[allow(warnings)]\nfn g() {}\n";
    let expected = ["a.rs lint_suppressions New 1 Warning"];
    check("a.rs", base, change, &expected);
}

#[test]
fn a_block_that_is_pasted_between_functions_that_share_another_is_new() {
    let both = format!("{{\n{}{}}}\n", block("total"), other_block());
    let one = format!("{{\n{}}}\n", block("total"));
    let base = format!("{}{}", function("f", &both), function("g", &one));
    let change = format!("{}{}", function("f", &both), function("g", &both));
    let found = reported(&[("a.rs", &base)], &[("a.rs", &change)]);
    let is_clone = |line: &&String| line.contains("exact_clones New");
    assert_eq!(found.iter().filter(is_clone).count(), 1, "{found:?}");
}

#[test]
fn the_rest_of_a_group_is_not_new_when_a_copy_is_deleted_or_edited() {
    let copies = |first: &str, second: &str| {
        let f = function("f", &block(first));
        format!("{f}{}", function("h", &block(second)))
    };
    let g = |name| function("g", &block(name));
    let base = [("a.rs", &*copies("total", "other")), ("b.rs", &*g("total"))];
    let none: [&str; 0] = [];
    let deleted = [base[0], ("b.rs", "")];
    assert_eq!(reported(&base, &deleted), none);
    let edited = g("renamed");
    assert_eq!(reported(&base, &[base[0], ("b.rs", &edited)]), none);
    let copied = format!("{edited}{}", function("i", &block("total")));
    let found = reported(&base, &[base[0], ("b.rs", &copied)]);
    assert_eq!(found, ["b.rs exact_clones New 2 Warning"]);
}

#[test]
fn the_blocks_inside_a_copy_that_is_edited_are_not_new() {
    let outer = |tail: &str| format!("{{\n{}{tail}}}\n", block("total"));
    let f = function("f", &outer("    end(1);\n"));
    let base = format!("{f}{}", function("g", &outer("    end(1);\n")));
    let change = format!("{f}{}", function("g", &outer("    end(1, 2);\n")));
    check("a.rs", &base, &change, &[]);
}

#[test]
fn renaming_a_type_that_copies_use_is_not_a_new_group() {
    let uses = block("total").replace("report(", "Foo::report(");
    let copies = format!("{}{}", function("f", &uses), function("g", &uses));
    let base = format!("struct Foo;\nimpl Foo {{\n{copies}}}\n");
    check("a.rs", &base, &base.replace("Foo", "Bar"), &[]);
    let edited = base.replace("finish(", "finish(1, ");
    check("a.rs", &base, &edited, &[]);
}

#[test]
fn an_overload_is_compared_with_the_one_that_is_most_like_it() {
    let int = |branches| format!("void f(int x) {}", body(branches, "x"));
    let double = |branches| format!("void f(double y) {}", body(branches, "y"));
    let base = format!("{}{}", int(30), double(12));
    let found = reported(&[("a.cpp", &base)], &[("a.cpp", &double(15))]);
    let metrics: Vec<&str> = found.iter().map(|line| line.as_str()).collect();
    assert!(
        metrics.contains(&"a.cpp cyclomatic_complexity Worse 16 Warning"),
        "{found:?}"
    );
    let edited = |text: String| text.replace("go3()", "other()");
    let added = format!("void f(char z) {{}}\n{}", edited(int(12)));
    check("a.cpp", &int(12), &added, &[]);
    let base = format!("{}{}", int(1), double(12));
    check("a.cpp", &base, &edited(double(12)), &[]);
    let base = format!("{}{}", int(12), double(1));
    let renamed = edited(int(12)).replace("void f", "void g");
    check("a.cpp", &base, &format!("{renamed}{}", double(1)), &[]);
}

#[test]
fn trait_implementations_are_told_apart_by_their_text() {
    let from = |name: &str, branches| {
        let body = body(branches, &name.to_lowercase());
        format!("impl From<{name}> for Foo {{\nfn from(v: {name}) -> Foo {body}}}\n")
    };
    let edited = from("A", 12).replace("go3()", "other()");
    let change = format!("{}{edited}", from("C", 1));
    check("a.rs", &from("A", 12), &change, &[]);
}

#[test]
fn a_function_that_moves_takes_its_suppressions_and_a_skipped_test_moves_too() {
    let kept = "pub fn kept() {}\n";
    let inner = "fn h(x: i32) {\n    #[allow(clippy::unwrap_used)]\n    let y = x;\n}\n";
    let outer = "#[allow(clippy::unwrap_used)]\nfn g(x: i32) { h(x); }\n";
    let test = "#[cfg(test)]\nmod tests {\n    #[test]\n    #[ignore]\n    fn t() { f(); }\n}\n";
    let none: [&str; 0] = [];
    for moved in [inner, outer, test] {
        let base = format!("{moved}{kept}");
        let before = [("src/a.rs", &*base), ("src/b.rs", kept)];
        let after = format!("{kept}{moved}");
        let change = [("src/a.rs", kept), ("src/b.rs", &*after)];
        assert_eq!(reported(&before, &change), none, "{moved}");
        let copied = [("src/a.rs", &*base), ("src/b.rs", &*after)];
        assert_eq!(reported(&before, &copied).len(), 1, "{moved}");
    }
}

#[test]
fn a_suppression_of_a_function_that_moved_away_excuses_no_other() {
    let moved = "#[allow(clippy::unwrap_used)]\nfn g(x: i32) { h(x); }\n";
    let other = "#[allow(clippy::panic)]\nfn other() {}\n";
    let base = [("src/a.rs", moved), ("src/b.rs", "fn k() {}\n")];
    let after = format!("fn k() {{}}\n{moved}");
    let found = reported(&base, &[("src/a.rs", other), ("src/b.rs", &after)]);
    assert_eq!(found, ["src/a.rs lint_suppressions New 1 Warning"]);
}

#[test]
fn an_inner_function_that_moves_takes_its_suppressions() {
    let inner = "    #[allow(clippy::unwrap_used)]\n    fn inner() { i(); }\n";
    let base = format!("fn f() {{\n{inner}    a();\n}}\n");
    let moved = format!("fn g() {{\n{inner}    b();\n}}\n");
    let before = [("src/a.rs", &*base), ("src/b.rs", "")];
    let none: [&str; 0] = [];
    let after = [
        ("src/a.rs", "fn f() {\n    a();\n}\n"),
        ("src/b.rs", &*moved),
    ];
    assert_eq!(reported(&before, &after), none);
}

#[test]
fn each_function_that_is_gone_or_edited_is_used_once() {
    let f = |parameter: &str| format!("void f({parameter} x) {}", body(12, "x"));
    let edited = |text: String| text.replace("go3()", "other()");
    let base = format!("{}{}", f("int"), f("double"));
    let g = edited(f("int")).replace("void f", "void g");
    let h = edited(f("int")).replace("void f", "void h");
    let one = format!("{}{g}", edited(f("double")));
    check("a.cpp", &base, &one, &[]);
    let found = reported(&[("a.cpp", &base)], &[("a.cpp", &format!("{one}{h}"))]);
    let complex = found.iter().filter(|line| line.contains("cyclomatic"));
    assert_eq!(complex.count(), 1, "{found:?}");
    let two = format!("{}{}", edited(f("double")), edited(f("char")));
    let found = reported(&[("a.cpp", &f("double"))], &[("a.cpp", &two)]);
    let complex = found.iter().filter(|line| line.contains("cyclomatic"));
    assert_eq!(complex.count(), 1, "{found:?}");
}

#[test]
fn a_function_that_moves_inside_its_file_is_old_also_when_its_place_is_taken() {
    let in_type = |name: &str, body: &str| format!("impl {name} {{\nfn f(x: i32) {body}}}\n");
    let base = in_type("A", &body(12, "x"));
    let change = format!(
        "{}{}",
        in_type("A", &body(14, "x")),
        in_type("B", &body(12, "x"))
    );
    let found = reported(&[("a.rs", &base)], &[("a.rs", &change)]);
    let complex: Vec<_> = found
        .iter()
        .filter(|line| line.contains("cyclomatic"))
        .collect();
    assert_eq!(complex, ["a.rs cyclomatic_complexity New 15 Warning"]);
}

fn long(first: &str, lines: usize) -> String {
    let lines = (0..lines).map(|n| format!("const C{n}: u8 = 0;\n"));
    format!(
        "{first}fn main() {{\n    run();\n}}\n{}",
        lines.collect::<String>()
    )
}

#[test]
fn the_length_of_a_file_does_not_depend_on_its_first_line() {
    for first in ["", "use a;\n"] {
        let found = reported(
            &[("a.rs", &long(first, 400))],
            &[("a.rs", &long(first, 900))],
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("a.rs file_length New"), "{found:?}");
        let found = reported(
            &[("a.rs", &long(first, 600))],
            &[("a.rs", &long(first, 1500))],
        );
        assert!(found[0].starts_with("a.rs file_length Worse"), "{found:?}");
    }
    check("a.rs", &long("", 600), &long("use a;\n", 590), &[]);
}

#[test]
fn a_suppression_after_a_function_is_not_in_it() {
    let one = "struct Foo {\n    Foo(int x) : x_(x) {}\n    int x_;\n};\n";
    let many = "void f() {\n    g();\n}\n";
    let expected = ["a.cpp lint_suppressions New 1 Warning"];
    for (base, change) in [
        (
            one,
            one.replace("{}", "{} // NOLINT(google-explicit-constructor)"),
        ),
        (many, many.replace("}", "} // NOLINT(some-check)")),
    ] {
        check("a.cpp", base, &change, &expected);
        check("a.cpp", &change, base, &[]);
    }
    let after = many.replace("}", "} // NOLINT(some-check)");
    let above = format!("// NOLINTNEXTLINE(some-check)\n{many}");
    check("a.cpp", &after, &above, &[]);
    check("a.cpp", &above, &after, &[]);
}

#[test]
fn equal_functions_are_each_compared_with_the_one_of_their_name() {
    let get = "    pub fn get(&self) -> u8 {\n        self.x.lock().unwrap()\n    }\n";
    let edited = get.replace("{\n", "{\n        log();\n");
    let file = |bodies: [&str; 3]| -> String {
        let names = ["A", "B", "C"].into_iter().zip(bodies);
        names
            .map(|(name, body)| format!("impl {name} {{\n{body}}}\n"))
            .collect()
    };
    let base = file([get; 3]);
    for change in [
        [&*edited, get, get],
        [get, &edited, get],
        [get, get, &edited],
        [get, &edited, &edited],
    ] {
        check("a.rs", &base, &file(change), &[]);
    }
    let method = |name: &str, branches| {
        format!(
            "struct {name} {{\nvoid f(int x) {}}};\n",
            body(branches, "x")
        )
    };
    let base = format!("{}{}", method("A", 12), method("B", 12));
    check(
        "a.cpp",
        &base,
        &format!("{}{}", method("A", 12), method("B", 11)),
        &[],
    );
}

#[test]
fn a_group_that_grew_is_worse_also_with_a_renamed_copy() {
    let copy = |name: &str, total: &str| function(name, &block(total));
    let base = format!(
        "{}{}{}",
        copy("f", "total"),
        copy("g", "total"),
        copy("r", "sum")
    );
    let change = format!("{base}{}", copy("h", "total"));
    check(
        "a.rs",
        &base,
        &change,
        &["a.rs exact_clones Worse 3 Warning"],
    );
}

#[test]
fn a_new_suppression_is_reported_where_it_is() {
    let g = "#[allow(dead_code)]\nfn g() {}\n";
    let s = "#[allow(dead_code)]\nstruct S;\n";
    let base = [
        ("src/a.rs", &*format!("{g}{s}")),
        ("src/b.rs", "fn k() {}\n"),
    ]
    .map(|(a, b)| (a, b.to_owned()));
    let change = [
        ("src/a.rs", format!("{s}{}", s.replace('S', "T"))),
        ("src/b.rs", format!("fn k() {{}}\n{g}")),
    ];
    let project = |files: &[(&str, String)]| {
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, &**text)).collect();
        Project::new(&files)
    };
    let (base, change) = (project(&base), project(&change));
    let found = compare(&base.analysis(), &change.analysis());
    let lines: Vec<usize> = found.iter().map(|found| found.finding().line()).collect();
    assert_eq!(lines, [3]);
}

#[test]
fn a_match_replaced_by_a_more_serious_one_is_reported() {
    let cast = "pub fn f(x: i32) -> u8 { x as u8 }\n";
    let transmute = "pub fn f(x: i32) -> u8 { std::mem::transmute(x) }\n";
    let expected = ["a.rs unsafe_code New 1 Error"];
    check("a.rs", cast, transmute, &expected);
    check("a.rs", transmute, cast, &[]);
    check("a.rs", cast, &transmute.replace("fn f", "fn g"), &expected);
    check("a.rs", transmute, &cast.replace("fn f", "fn g"), &[]);
    let two_casts = "pub fn f(x: i32) -> u8 { x as u8; y as u8 }\n";
    let both = "pub fn f(x: i32) -> u8 { x as u8; std::mem::transmute(x) }\n";
    check("a.rs", two_casts, both, &expected);
    check("a.rs", both, two_casts, &[]);
    let more = "pub fn f(x: i32) -> u8 { z as u8; w as u8; std::mem::transmute(x) }\n";
    let found = [
        "a.rs unsafe_code New 1 Error",
        "a.rs unsafe_code New 1 Info",
    ];
    let mut reports = reported(&[("a.rs", cast)], &[("a.rs", more)]);
    reports.sort();
    assert_eq!(reports, found);
}

#[test]
fn a_suppression_before_a_function_is_not_in_it() {
    let many = "void f() {\n    g();\n}\n";
    let change = format!("/* NOLINT(some-check) */ {many}");
    check(
        "a.cpp",
        many,
        &change,
        &["a.cpp lint_suppressions New 1 Warning"],
    );
}

#[test]
fn an_edited_function_keeps_its_suppressions() {
    let inside = "    #[allow(clippy::panic)]\n    let y = 1;\n";
    let body = body(12, "x").replacen("{\n", &format!("{{\n{inside}"), 1);
    let base = format!("fn f(x: u8) {body}");
    check("a.rs", &base, &base.replace("go3()", "other()"), &[]);
}

#[test]
fn a_renamed_type_gives_nothing_new_whatever_the_severities() {
    let a = "    pub fn a(&self) -> Foo { g().expect(\"a\") }\n";
    let b = "    pub fn b(&self) -> Foo { h().unwrap() }\n";
    let base = format!("impl Foo {{\n{a}{b}}}\n");
    check("a.rs", &base, &base.replace("Foo", "Bar"), &[]);
    let both = base.replace("h().unwrap()", "h().unwrap() + i().expect(\"b\")");
    check("a.rs", &both, &base.replace("Foo", "Bar"), &[]);
    let casts = "int Foo::a(int x) { return static_cast<int>(x); }\nFoo* Foo::b(int* p) { return reinterpret_cast<Foo*>(p); }\n";
    check("a.cpp", casts, &casts.replace("Foo", "Bar"), &[]);
}

#[test]
fn more_serious_matches_are_new_in_a_renamed_function_too() {
    let base = "pub fn f() { g().unwrap(); h().expect(\"a\"); }\n";
    let change = "pub fn f2() { g().unwrap(); h().unwrap(); }\n";
    check(
        "a.rs",
        base,
        change,
        &["a.rs panicking_shortcuts New 1 Warning"],
    );
    let one =
        "pub fn f() { a().unwrap(); b().expect(\"\"); c().expect(\"\"); d().expect(\"\"); }\n";
    let all = one
        .replace("expect(\"\")", "unwrap()")
        .replace("fn f", "fn f2");
    let expected = ["a.rs panicking_shortcuts New 1 Warning"; 3];
    check("a.rs", one, &all, &expected);
}

#[test]
fn overloads_on_one_line_keep_their_order() {
    let base = "struct Foo {\n    Foo(int x) : x_(x) {}\n    Foo(void* p) : x_((long)p) {}\n    int x_;\n};\n";
    check("a.cpp", base, &base.replace("x_", "m_x"), &[]);
    let same_words = "void f(int* a) { (long)a; }\nvoid f(int& a) { (long)a; (long)a; }\n";
    let edited = same_words.replace("a", "b");
    check("a.cpp", same_words, &edited, &[]);
}

#[test]
fn overloads_with_the_same_words_keep_their_place() {
    let base = "void f(int* a) { long(a); }\n                void f(int& a) { (long)a; }\n";
    let renamed = base.replace("a)", "b)").replace(")a", ")b");
    check("a.cpp", base, &renamed, &[]);
    check("a.cpp", &format!("void z() {{}}\n{base}"), &renamed, &[]);
}

#[test]
fn an_overload_that_gets_worse_is_reported_when_another_gets_better_or_goes() {
    let of =
        |kind: &str, branches| format!("void visit(const {kind}& node) {}", body(branches, "node"));
    let base = format!("{}{}", of("Binary", 30), of("Unary", 4));
    let grown = of("Unary", 20);
    for change in [format!("{}{grown}", of("Binary", 8)), grown.clone()] {
        let found = reported(&[("a.cpp", &base)], &[("a.cpp", &change)]);
        let expected = "a.cpp cyclomatic_complexity New 21 Error".to_owned();
        assert!(found.contains(&expected), "{found:?}");
    }
}

#[test]
fn an_attribute_does_not_make_another_overload_more_alike() {
    let of = |kind: &str, text: &str| format!("impl H<{kind}> for T {{\n{text}}}\n");
    let f = |kind: &str, body: &str| of(kind, &format!("fn f(p: {kind}) {{ {body} }}\n"));
    let base = f("P1", "a().unwrap();");
    let allowed = of(
        "P1",
        "#[allow(clippy::unwrap_used)]\nfn f(p: P1) { a().unwrap(); }\n",
    );
    let change = format!("{}{allowed}", f("P2", "b(); c(); d(); a().unwrap();"));
    let (base, change) = (
        Project::new(&[("a.rs", &base)]),
        Project::new(&[("a.rs", &change)]),
    );
    let found = compare(&base.analysis(), &change.analysis());
    let found: Vec<_> = found
        .iter()
        .map(|found| (found.finding().metric(), found.finding().line()))
        .collect();
    let of_the_new_one = ("panicking_shortcuts", 2);
    assert_eq!(found, [of_the_new_one, ("lint_suppressions", 5)]);
}

#[test]
fn text_that_goes_away_beside_a_function_leaves_no_room_for_a_suppression() {
    let base = "#[allow(dead_code)] fn f() {} // old\n";
    let change = "#[allow(dead_code)] fn f() {}\n#[allow(clippy::panic)]\nstruct T;\n";
    check(
        "a.rs",
        base,
        change,
        &["a.rs lint_suppressions New 1 Warning"],
    );
    let base = "extern \"C\" void f() { // NOLINT(a)\n    g();\n}\n";
    let change = "extern \"C\" {\nvoid f() { // NOLINT(a)\n    g();\n}\n}\nint z; // NOLINT(b)\n";
    check(
        "a.cpp",
        base,
        change,
        &["a.cpp lint_suppressions New 1 Warning"],
    );
    let inside = "void f() {\n    g(); // NOLINT(a)\n} // old\n";
    let files = [("src/a.cpp", inside), ("src/b.cpp", "int x;\n")];
    let moved = format!("int x;\n{inside}");
    let none: [&str; 0] = [];
    assert_eq!(
        reported(&files, &[("src/a.cpp", ""), ("src/b.cpp", &moved)]),
        none
    );
}

#[test]
fn a_new_function_does_not_come_from_one_that_got_better() {
    let of = |name: &str, kind: &str, branches| {
        format!("void {name}({kind} node) {}", body(branches, "node"))
    };
    let base = format!("{}{}", of("f", "int", 30), of("f", "double", 4));
    let change = format!("{}{}", of("f", "int", 8), of("g", "char", 20));
    let found = reported(&[("a.cpp", &base)], &[("a.cpp", &change)]);
    let expected = "a.cpp cyclomatic_complexity New 21 Error".to_owned();
    assert!(found.contains(&expected), "{found:?}");
}

#[test]
fn a_function_is_not_renamed_when_another_one_has_its_name() {
    let of = |owner: &str, name: &str, word: &str| {
        let body = body(12, "x").replace("go", word);
        format!("impl {owner} {{\nfn {name}(x: u8) {body}}}\n")
    };
    let base = format!("{}{}", of("A", "f", "go"), of("B", "f", "run"));
    let renamed = of("A", "g", "go").replace("go3()", "changed()");
    let change = format!("{}{renamed}", of("A", "f", "run"));
    let expected = ["a.rs cyclomatic_complexity New 13 Warning"];
    check("a.rs", &base, &change, &expected);
}

#[test]
fn new_lines_in_a_function_leave_no_room_for_a_suppression() {
    let base = "fn f() { #[allow(clippy::unwrap_used)] let x = 1; } // old\n";
    let lines = "fn f() {\n    #[allow(clippy::unwrap_used)]\n    let x = 1;\n} // old\n";
    check("a.rs", base, lines, &[]);
    check("a.rs", lines, base, &[]);
    let change = format!("{lines}#[allow(clippy::panic)]\nstruct T;\n");
    check(
        "a.rs",
        base,
        &change,
        &["a.rs lint_suppressions New 1 Warning"],
    );
}

#[test]
fn a_renamed_function_takes_the_next_one_when_the_most_alike_is_taken() {
    let f = |name: &str, body: String| format!("fn {name}(x: u8) {body}");
    let one = body(12, "x");
    let other = one.replace("go", "run");
    let base = format!("{}{}", f("a", one.clone()), f("b", other));
    let near_one = one.replace("go3()", "changed()");
    let words = ["go0", "go1", "go2", "go3", "go4"];
    let between = words.iter().fold(one, |text, word| {
        text.replace(
            &format!("{word}("),
            &format!("{}(", word.replace("go", "run")),
        )
    });
    let change = format!("{}{}", f("c", near_one), f("d", between));
    check("a.rs", &base, &change, &[]);
}

#[test]
fn old_functions_around_code_that_becomes_readable_are_a_known_false_alarm() {
    let f = format!("void f(int x) {}", body(12, "x"));
    let base = format!("#define BEGIN(x) \\\n{f}");
    let change = format!("#define BEGIN(x)\n{f}");
    let found = reported(&[("a.cpp", &base)], &[("a.cpp", &change)]);
    assert_eq!(found, ["a.cpp cyclomatic_complexity New 13 Warning"]);
}

#[test]
fn one_word_of_a_comment_that_becomes_code_is_not_the_same_text() {
    let base = "fn f() {\n    // unsafe\n    { g(); }\n}\n";
    let change = "fn f() {\n    //\n    unsafe\n    { g(); }\n}\n";
    check("a.rs", base, change, &["a.rs unsafe_code New 1 Warning"]);
}

#[test]
fn a_project_with_many_groups_is_compared_in_a_short_time() {
    let file = |from: usize, word: &str| -> String {
        let functions = (from..from + 20).flat_map(|group| {
            ["f", "g"].map(|name| {
                let text = block("total").replace("report(", &format!("{word}{group}(1, "));
                function(
                    &format!("{name}{group}"),
                    &text.replace("10", &group.to_string()),
                )
            })
        });
        functions.collect()
    };
    let project = |word: &str| {
        let files: Vec<(String, String)> = (0..40)
            .map(|n| (format!("src/m{n}.rs"), file(n * 20, word)))
            .collect();
        let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (&**a, &**b)).collect();
        Project::new(&files)
    };
    let (base, change) = (project("report"), project("show"));
    let start = std::time::Instant::now();
    compare(&base.analysis(), &change.analysis());
    let took = start.elapsed();
    assert!(took.as_secs() < 5, "{took:?}");
}
