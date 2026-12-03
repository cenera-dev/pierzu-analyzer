//! A parse error leaves unmeasured only what it touches.

use crate::support::{TempRepo, pierzu, stderr, stdout};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Counts = BTreeMap<(String, u64), usize>;

/// `(metric, line)` of each finding, for each file.
fn check(repo: &TempRepo) -> BTreeMap<String, Counts> {
    let output = pierzu(repo, &["check", ".", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let mut files: BTreeMap<String, Counts> = BTreeMap::new();
    for finding in report["findings"].as_array().unwrap() {
        let file = finding["file"].as_str().unwrap().to_owned();
        let metric = finding["metric"].as_str().unwrap().to_owned();
        let place = (metric, finding["line"].as_u64().unwrap());
        *files.entry(file).or_default().entry(place).or_default() += 1;
    }
    files
}

#[track_caller]
fn assert_findings(name: &str, file: &str, source: &str, expected: &[(&str, u64)]) {
    let repo = TempRepo::new(&format!("around-{name}"));
    repo.write(
        "pierzu.toml",
        "[metrics.parameter_count]\nwarn = 2\n[metrics.function_length]\nwarn = 3\n\
         [metrics.cyclomatic_complexity]\nwarn = 2\n[metrics.file_length]\nwarn = 5\n",
    );
    repo.write(file, source);
    let found = check(&repo).remove(file).unwrap_or_default();
    let found: Vec<(&str, u64)> = found
        .keys()
        .map(|(metric, line)| (metric.as_str(), *line))
        .collect();
    assert_eq!(found, expected, "{source}");
}

#[test]
fn code_outside_functions_keeps_its_findings() {
    assert_findings(
        "outside",
        "src/a.cpp",
        "// TODO: later\nstruct S { void (*cb)() = [] { abort(); }; };\nvoid bad(R* r) { (r->*(e))(); }\n",
        &[
            ("panicking_shortcuts", 2),
            ("stubs", 1),
            ("unreadable_code", 3),
        ],
    );
}

#[test]
fn a_parameter_read_in_unreadable_code_is_not_called_ignored() {
    assert_findings(
        "fake",
        "src/a.cpp",
        "int f(int x) {\n#define ENABLED \n    use(x);\n    return 0;\n}\n",
        &[
            ("file_length", 1),
            ("function_length", 1),
            ("unreadable_code", 2),
        ],
    );
    assert_findings(
        "fake-blanked",
        "src/a.cpp",
        "int f(R* r, int x) {\n    (r->*(event))(x);\n    return 0;\n}\n",
        &[
            ("function_length", 1),
            ("parameter_count", 1),
            ("unreadable_code", 2),
        ],
    );
}

#[test]
fn metrics_of_the_whole_file_are_measured() {
    assert_findings(
        "whole-file",
        "src/a.cpp",
        "int a;\nint b; // NOLINT\nint c;\nint d;\nint e;\nvoid bad(R* r) { (r->*(e))(); }\n",
        &[
            ("file_length", 1),
            ("lint_suppressions", 2),
            ("unreadable_code", 6),
        ],
    );
}

#[test]
fn a_function_with_an_error_keeps_what_the_error_does_not_touch() {
    assert_findings(
        "function",
        "src/a.cpp",
        "void bad(R* r, int a) {\n  if (a) { abort(); }\n  (r->*(e))();\n}\n",
        &[
            ("function_length", 1),
            ("panicking_shortcuts", 2),
            ("parameter_count", 1),
            ("unreadable_code", 3),
        ],
    );
    assert_findings(
        "function-rust",
        "src/a.rs",
        "fn bad(v: Option<i32>, a: bool) {\n    if a { v.unwrap(); }\n    let = = ;\n}\n",
        &[
            ("function_length", 1),
            ("panicking_shortcuts", 2),
            ("parameter_count", 1),
            ("unreadable_code", 3),
        ],
    );
}

#[test]
fn what_the_error_touches_is_not_reported() {
    assert_findings(
        "catch-with-error",
        "src/a.cpp",
        "void f() {\n  try { g(); } catch (...) { = = ; }\n}\n",
        &[("function_length", 1), ("unreadable_code", 2)],
    );
    assert_findings(
        "error-in-discarded-call",
        "src/a.rs",
        "fn f() { let _ = g(|| { let = ; }); }\n",
        &[("unreadable_code", 1)],
    );
}

#[test]
fn nothing_inside_unreadable_code_is_reported() {
    assert_findings(
        "inside",
        "src/a.cpp",
        "int broken( {\n    abort();\n}\n",
        &[("unreadable_code", 1)],
    );
    assert_findings(
        "line-of-the-error",
        "src/a.cpp",
        "int a = = 1; // NOLINT\nint b; // NOLINT\n",
        &[("lint_suppressions", 2), ("unreadable_code", 1)],
    );
}

#[test]
fn a_method_name_is_reported_when_only_its_receiver_has_the_error() {
    assert_findings(
        "receiver",
        "src/a.rs",
        "fn f() { g(|| { let = ; }).unwrap(); }\n",
        &[("panicking_shortcuts", 1), ("unreadable_code", 1)],
    );
}

#[test]
fn parameters_with_an_error_are_not_counted() {
    assert_findings(
        "parameters",
        "src/a.cpp",
        "void f(int a, int b = = 1, int c) { g(); }\n",
        &[("unreadable_code", 1)],
    );
}

#[test]
fn a_suppression_over_unreadable_code_is_not_called_unused() {
    let source = |statement: &str| {
        format!(
            "void f(R* r) {{\n  // pierzu-ignore panicking_shortcuts: checked\n  {statement}\n}}\n"
        )
    };
    assert_findings(
        "suppression-unreadable",
        "src/a.cpp",
        &source("(r->*(e))();"),
        &[("function_length", 1), ("unreadable_code", 3)],
    );
    assert_findings(
        "suppression-readable",
        "src/a.cpp",
        &source("g();"),
        &[("function_length", 1), ("suppression_problem", 2)],
    );
}

#[test]
fn a_preprocessor_line_that_takes_the_function_below_is_reported() {
    for (name, line) in [
        ("space", "#define E "),
        ("slash", "#pragma message(\"a\") ///"),
    ] {
        assert_findings(
            &format!("swallowed-{name}"),
            "src/a.cpp",
            &format!("int a;\n{line}\nvoid f() {{ abort(); }}\nvoid g() {{ abort(); }}\n"),
            &[("panicking_shortcuts", 4), ("unreadable_code", 2)],
        );
    }
}

#[test]
fn a_preprocessor_line_that_takes_code_changes_no_other_finding() {
    let source = |line: &str| format!("int f(int a, int b, int c) {{\n{line}\n  return 1;\n}}\n");
    let findings = [("function_length", 1), ("parameter_count", 1)];
    assert_findings(
        "swallowed-none",
        "src/a.cpp",
        &source("#define E"),
        &findings,
    );
    assert_findings(
        "swallowed-inside",
        "src/a.cpp",
        &source("#define E "),
        &[&findings[..], &[("unreadable_code", 2)]].concat(),
    );
}

#[test]
fn each_preprocessor_line_that_takes_code_is_reported_next_to_the_first_error() {
    assert_findings(
        "swallowed-each",
        "src/a.cpp",
        "#define E \nint b;\nvoid bad(R* r) { (r->*(e))(); }\n#define E \n",
        &[("unreadable_code", 1), ("unreadable_code", 3)],
    );
    assert_findings(
        "swallowed-suppressed",
        "src/a.cpp",
        "// pierzu-ignore unreadable_code: ok\n#define E \nint b;\nvoid bad(R* r) { (r->*(e))(); }\n",
        &[("unreadable_code", 4)],
    );
    assert_findings(
        "swallowed-twice",
        "src/a.cpp",
        "#define E \nint b;\n#define E \nint c;\n",
        &[("unreadable_code", 1), ("unreadable_code", 3)],
    );
}

#[test]
fn a_call_of_an_operator_by_its_name_is_not_a_call_of_the_object() {
    assert_findings(
        "operator-call",
        "src/a.cpp",
        "void f(L exit) { exit.operator()([] { abort(); }); }\nvoid g(L exit) { exit(1); }\n",
        &[("panicking_shortcuts", 1), ("panicking_shortcuts", 2)],
    );
    assert_findings(
        "operator-call-test",
        "src/a_test.cpp",
        "TEST(A, b) { GTEST_SKIP.operator()(1); }\n",
        &[("tests_without_assertions", 1)],
    );
    let repo = TempRepo::new("around-operator-recursion");
    repo.write("pierzu.toml", "[metrics.cognitive_complexity]\nwarn = 1\n");
    repo.write(
        "src/a.cpp",
        "void f(L f) { f.operator()(1); }\nvoid g() { g(); }\n",
    );
    let found = check(&repo).remove("src/a.cpp").unwrap_or_default();
    assert_eq!(
        found.into_keys().collect::<Vec<_>>(),
        [("cognitive_complexity".to_owned(), 2)]
    );
}

#[test]
fn small_standard_forms_keep_the_functions_around_them() {
    for (name, form) in [
        ("instantiation", "template class S<int>;"),
        (
            "bit-field",
            "struct B { unsigned a : 3 = 1; unsigned : 0; };",
        ),
        ("pack", "struct O : T { using T::operator()...; };"),
        ("operator", "int o = s.operator+(1);"),
        ("typename", "auto t = typename T::type{};"),
        ("typeid", "auto& i = typeid(int);"),
    ] {
        assert_findings(
            &format!("standard-{name}"),
            "src/a.cpp",
            &format!("void f() {{ abort(); }}\n{form}\nvoid g() {{ abort(); }}\n"),
            &[("panicking_shortcuts", 1), ("panicking_shortcuts", 3)],
        );
    }
}

#[test]
fn an_unused_suppression_below_taken_code_is_reported() {
    assert_findings(
        "swallowed-unused",
        "src/a.cpp",
        "#define E \nint x;\n// pierzu-ignore panicking_shortcuts: ok\nint y;\n",
        &[("suppression_problem", 3), ("unreadable_code", 1)],
    );
}

#[test]
fn a_suppression_over_code_taken_by_a_preprocessor_line_is_not_called_unused() {
    let source = |line: &str| {
        format!("// pierzu-ignore panicking_shortcuts: checked\n{line}\nvoid f() {{ abort(); }}\n")
    };
    assert_findings(
        "swallowed-suppression",
        "src/a.cpp",
        &source("#pragma "),
        &[("unreadable_code", 2)],
    );
    assert_findings(
        "swallowed-suppression-none",
        "src/a.cpp",
        &source("#pragma once"),
        &[("panicking_shortcuts", 3), ("suppression_problem", 1)],
    );
}

/// The findings other than `unreadable_code` with the default configuration.
fn default_findings(name: &str, file: &str, source: &str) -> Vec<(String, u64)> {
    let repo = TempRepo::new(&format!("around-{name}"));
    repo.write(file, source);
    let found = check(&repo).remove(file).unwrap_or_default();
    found
        .into_keys()
        .filter(|(metric, _)| metric != "unreadable_code")
        .collect()
}

#[test]
fn valid_code_that_the_parser_cannot_read_gets_no_false_finding() {
    let members = "    int member;\n".repeat(60);
    for (name, source) in [
        ("exported", format!("class API Foo : public Bar {{\npublic:\n{members}}};\n")),
        ("next-test", "TEST_CASE(\"z\") {\n  (r->*(e))();\n}\nTEST_CASE(\"x\") {\n  abort();\n}\n".into()),
        ("two-next-tests", "TEST_CASE(\"z\") {\n  (r->*(e))();\n}\nTEST_CASE(\"x\") {\n  abort();\n}\nTEST_CASE(\"y\") {\n  abort();\n}\n".into()),
        ("test-in-namespace", "namespace n {\nTEST_CASE(\"z\") {\n  (r->*(e))();\n}\nTEST_CASE(\"x\") {\n  abort();\n}\n}\n".into()),
        ("scenario-method", "SCENARIO_METHOD(F, \"x\") {\n  abort();\n}\n".into()),
        ("data-test", "BOOST_DATA_TEST_CASE(name, data::xrange(3) ^ data::make(a), x, y) {\n  abort();\n}\n".into()),
        ("decorated-test", "BOOST_AUTO_TEST_CASE(name, *utf::tolerance(0.1)) {\n  abort();\n}\n".into()),
        ("macro-before-test", "MYAPI TEST_CASE(\"x\") {\n  abort();\n}\n".into()),
        ("doctest", "TEST_CASE(\"a\") {\n  SUBCASE(\"b\") { (r->*(e))(); }\n}\nTEST_CASE(\"x\") {\n  // TODO: more\n  abort();\n}\n".into()),
        ("suppressed-consteval", "void f() {\n  // pierzu-ignore panicking_shortcuts: r\n  if consteval { abort(); }\n}\n".into()),
    ] {
        assert_eq!(default_findings(name, "src/a.cpp", &source), [], "{source}");
    }
    for (name, source) in [
        (
            "handled",
            "fn f() { if let Err(_) = g() {} = else { log() } }\n",
        ),
        (
            "comment-inside",
            "fn f() {\n g(a, =\n // pierzu-ignore panicking_shortcuts: r\n b);\n}\n",
        ),
    ] {
        assert_eq!(default_findings(name, "src/a.rs", source), [], "{source}");
    }
}

#[test]
fn qualifiers_in_an_unsafe_extern_block_are_read_and_hide_no_finding() {
    let block = "unsafe extern \"C\" {\n    pub safe fn version() -> u32;\n    pub fn create(out: *mut *mut u8) -> i32;\n    pub unsafe fn release(value: *mut u8);\n    pub safe static LIMIT: u32;\n}\n";
    let use_it = "pub fn read(p: *const u8) -> u8 {\n    unsafe { *p }\n}\n";
    let findings = |name: &str, source: &str| {
        let repo = TempRepo::new(&format!("around-{name}"));
        repo.write("src/a.rs", source);
        let found = check(&repo).remove("src/a.rs").unwrap_or_default();
        found.into_keys().collect::<Vec<_>>()
    };
    assert_eq!(
        findings("unsafe-extern", &format!("{block}{use_it}")),
        [("unsafe_code".to_owned(), 8)]
    );
    let broken = block.replace("u32;\n    pub fn", "u32\n    pub fn");
    assert_eq!(
        findings("unsafe-extern-broken", &format!("{broken}{use_it}")),
        [
            ("unreadable_code".to_owned(), 2),
            ("unsafe_code".to_owned(), 8)
        ]
    );
}

#[test]
fn an_error_in_the_next_statement_hides_nothing() {
    let source = "fn f(a: bool, x: Option<()>) {\n    if a { x.unwrap() }\n    let = ;\n}\n";
    let expected = [("panicking_shortcuts".to_owned(), 2)];
    assert_eq!(
        default_findings("next-statement", "src/a.rs", source),
        expected
    );
}

#[test]
fn a_test_whose_head_is_unreadable_is_not_production_code_wherever_it_stands() {
    let test = "SCENARIO_METHOD(F, \"x\") {\n  abort();\n}\n";
    for (name, before, after) in [
        ("in-namespace", "namespace n {\n", "}\n"),
        ("in-linkage", "extern \"C++\" {\n", "}\n"),
        ("in-conditional", "#if A\n", "#endif\n"),
    ] {
        let source = format!("{before}{test}{after}");
        assert_eq!(default_findings(name, "src/a.cpp", &source), [], "{source}");
    }
}

#[track_caller]
fn assert_default(name: &str, source: &str, expected: &[(&str, u64)]) {
    let found = default_findings(name, "src/a.cpp", source);
    let found: Vec<_> = found
        .iter()
        .map(|(metric, line)| (metric.as_str(), *line))
        .collect();
    assert_eq!(found, expected, "{source}");
}

const IGNORE: &str = "// pierzu-ignore panicking_shortcuts, unsafe_code: r";

#[test]
fn a_suppression_does_not_leave_the_block_it_is_in() {
    for (name, last) in [
        ("macro", "MAC(x)"),
        ("error", "a = = ;"),
        ("call", "(r->*(e))();"),
    ] {
        let source =
            format!("void f() {{\n  if (x) {{\n    {IGNORE}\n    {last}\n  }}\n  abort();\n}}\n");
        assert_default(
            &format!("block-{name}"),
            &source,
            &[("panicking_shortcuts", 6)],
        );
    }
}

#[test]
fn a_suppression_over_a_function_does_not_reach_the_next_item() {
    for (name, item) in [
        ("function", "void f(R* r) { g(); a = = ; }"),
        ("valid-function", "void f(R* r) { (r->*(e))(); }"),
        ("struct", "struct A { int b = = ; };"),
        ("macro-function", "void f() { foo(1) MAC }"),
    ] {
        let source = format!("{IGNORE}\n{item}\nint q = (int)b;\n");
        assert_default(&format!("next-{name}"), &source, &[("unsafe_code", 3)]);
    }
}

#[test]
fn a_suppression_over_a_member_does_not_reach_the_next_member() {
    let source =
        format!("struct S {{\n  {IGNORE}\n  void f() {{ a = = ; }}\n  int z = (int)1;\n}};\n");
    assert_default("next-member", &source, &[("unsafe_code", 4)]);
}

#[test]
fn a_suppression_over_a_statement_does_not_reach_the_next_one() {
    for (name, body) in [("call", "(r->*(e))();"), ("error", "a = = ;")] {
        let source = format!("void f() {{\n  {IGNORE}\n  if (x) {{ {body} }}\n  abort();\n}}\n");
        assert_default(
            &format!("after-{name}"),
            &source,
            &[("panicking_shortcuts", 4)],
        );
    }
}

#[test]
fn a_call_cut_off_from_its_receiver_is_not_the_global_function() {
    for (name, body) in [
        ("dot", "obj. M2 exit(1);"),
        ("arrow", "obj-> M2 exit(1);"),
        ("template", "typename U::template Q<int>{}.exit(1);"),
    ] {
        let source = format!("template <class U> void f(R obj) {{\n  {body}\n}}\n");
        assert_default(&format!("receiver-{name}"), &source, &[]);
    }
    let source = "void f(R* r) {\n  (r->*(e))();\n  exit(1);\n}\n";
    assert_default("no-receiver", source, &[("panicking_shortcuts", 3)]);
}

#[test]
fn only_a_bare_call_in_the_same_statement_can_have_lost_its_receiver() {
    let after_macro = "void f() {\n  LOG(a)\n  exit(1);\n}\n";
    assert_default("macro-call", after_macro, &[("panicking_shortcuts", 3)]);
    let method = "fn f() {\n    g(a. = 1).unwrap();\n}\n";
    let expected = [("panicking_shortcuts".to_owned(), 2)];
    assert_eq!(default_findings("method", "src/a.rs", method), expected);
}

#[test]
fn a_lambda_assigned_in_a_lost_test_is_not_production_code() {
    let source =
        "TEST_CASE(\"z\") {\n  (r->*(e))();\n}\nTEST_CASE(\"x\") {\n  cb = [] { abort(); };\n}\n";
    assert_default("assigned-in-test", source, &[]);
}

#[test]
fn a_receiver_is_lost_whatever_stands_between_it_and_the_name() {
    for (name, body) in [
        ("brace", "obj. MB({1}) exit(1);"),
        ("semicolon-string", "obj. STR(\";\") exit(1);"),
        ("brace-string", "obj. STR(\"}\") exit(1);"),
        ("comment-before", "obj. /* ; */ M2 exit(1);"),
        ("comment-after", "obj. M2 /* ; */ exit(1);"),
    ] {
        let source = format!("void f(Q obj) {{\n  {body}\n}}\n");
        assert_default(&format!("between-{name}"), &source, &[]);
    }
}

#[test]
fn a_lambda_assigned_to_a_call_in_a_lost_test_is_not_production_code() {
    for (name, target) in [
        ("call", "cfg()"),
        ("member", "m.cfg(1)"),
        ("call-of-call", "cfg(1)()"),
    ] {
        for (kind, before, head) in [
            (
                "test",
                "TEST_CASE(\"z\") {\n  (r->*(e))();\n}\n",
                "TEST_CASE(\"x\") {",
            ),
            ("scenario", "", "SCENARIO_METHOD(F, \"x\") {"),
            (
                "after-scenario",
                "SCENARIO_METHOD(F, \"z\") {\n  (r->*(e))();\n}\n",
                "SCENARIO_METHOD(F, \"x\") {",
            ),
        ] {
            let source = format!("{before}{head}\n  {target} = [] {{ abort(); }};\n}}\n");
            assert_default(&format!("target-{name}-{kind}"), &source, &[]);
        }
    }
}

#[test]
fn a_function_pointer_holding_a_lambda_is_not_a_lost_function() {
    for (name, source, line) in [
        (
            "after",
            "void f(R* r) {\n  (r->*(e))();\n}\nvoid (*cb)() = [] { abort(); };\n",
            4,
        ),
        (
            "before",
            "void (*cb)() = [] { abort(); };\nvoid f(R* r) {\n  (r->*(e))();\n}\n",
            1,
        ),
    ] {
        assert_default(
            &format!("lambda-{name}"),
            source,
            &[("panicking_shortcuts", line)],
        );
    }
    let lost_test = "SCENARIO_METHOD(F, \"x\") {\n  cb = [] { abort(); };\n}\n";
    assert_default("lambda-in-test", lost_test, &[]);
}

#[test]
fn a_suppression_covers_only_what_the_parser_read_as_its_code() {
    let source =
        format!("void f() {{\n  {IGNORE}\n  MAC(a)\n  if (x) {{\n    abort();\n  }}\n}}\n");
    assert_default("split", &source, &[("panicking_shortcuts", 5)]);
}

#[test]
fn functions_without_errors_are_measured_as_in_a_file_without_errors() {
    for (name, source, lines) in [
        (
            "split-namespace",
            "#ifdef A\nnamespace a {\n#else\nnamespace b {\n#endif\nvoid a() { abort(); }\nvoid c() { abort(); }\n}\n",
            vec![6, 7],
        ),
        (
            "split-function",
            "#ifdef A\nvoid f(int a) {\n#else\nvoid f(int a, int b) {\n#endif\n  abort();\n}\n",
            vec![6],
        ),
    ] {
        let expected: Vec<_> = lines
            .into_iter()
            .map(|line| ("panicking_shortcuts".to_owned(), line))
            .collect();
        assert_eq!(
            default_findings(name, "src/a.cpp", source),
            expected,
            "{source}"
        );
    }
}

#[test]
fn pointers_to_members_and_functions_like_comparisons_are_measured_like_ordinary_code() {
    let forms = [
        ("using P = int (S::*)(int);", "using P = int (   *)(int);"),
        ("typedef int (S::*Q)(int);", "typedef int (   *Q)(int);"),
        (
            "struct Z { int S::*p; void m() { abort(); } };",
            "struct Z { int    *p; void m() { abort(); } };",
        ),
        (
            "int f(S* a = {}, int b, int c) {\n  if (a) { abort(); }\n  return (int)b;\n}",
            "int f(S* a     , int b, int c) {\n  if (a) { abort(); }\n  return (int)b;\n}",
        ),
        (
            "int g(R* r, int b, int c) {\n  if (b) { (r->*e)(b); }\n  abort();\n}",
            "int g(R* r, int b, int c) {\n  if (b) { (r-> e)(b); }\n  abort();\n}",
        ),
    ];
    let source = |form: fn(&(&'static str, &'static str)) -> &'static str| -> String {
        forms
            .iter()
            .map(|pair| format!("{}\n", form(pair)))
            .collect()
    };
    let repo = TempRepo::new("around-forms");
    repo.write(
        "pierzu.toml",
        "[metrics.parameter_count]\nwarn = 2\n[metrics.cyclomatic_complexity]\nwarn = 2\n",
    );
    repo.write("src/a.cpp", source(|pair| pair.0));
    let found = check(&repo).remove("src/a.cpp");
    repo.write("src/a.cpp", source(|pair| pair.1));
    assert!(
        found.as_ref().is_some_and(|found| found.len() > 6),
        "{found:?}"
    );
    assert_eq!(found, check(&repo).remove("src/a.cpp"));
}

#[test]
fn functions_that_differ_in_a_pointer_to_member_are_not_clones() {
    let function = |name: &str, value: &str| {
        let lines: String = (0..14)
            .map(|line| format!("  total += r{line} * limit + offset({value}, {line});\n"))
            .collect();
        format!("int {name}(R* r, int limit) {{\n  int total = 0;\n{lines}  return total;\n}}\n")
    };
    let repo = TempRepo::new("around-clones");
    let clones = |first: &str, second: &str| {
        repo.write("src/a.cpp", function("a", first) + &function("b", second));
        let found = check(&repo).remove("src/a.cpp").unwrap_or_default();
        found
            .keys()
            .filter(|(metric, _)| metric.ends_with("_clones"))
            .count()
    };
    assert!(clones("r->*p", "r->*p") > 0);
    assert_eq!(clones("r->*p", "r->p"), 0);
    let cast = |class: &str| format!("static_cast<int ({class}::*)(int)>(q)");
    assert!(clones(&cast("S"), &cast("S")) > 0);
    assert_eq!(clones(&cast("S"), &cast("T")), 0);
}

#[test]
fn blank_code_for_the_parser_counts_as_lines_of_code() {
    let qualifier = "using P = int (\n  S::\n  *)(int);\n";
    let length = |code: &str| {
        let repo = TempRepo::new("around-lines");
        repo.write("pierzu.toml", "[metrics.file_length]\nwarn = 1\n");
        repo.write("src/a.cpp", code);
        let output = pierzu(&repo, &["check", ".", "--format", "json"]);
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let findings = report["findings"].as_array().unwrap();
        let file_length = findings
            .iter()
            .find(|finding| finding["metric"] == "file_length")
            .unwrap();
        file_length["message"].as_str().unwrap().to_owned()
    };
    assert_eq!(length(qualifier), length("int a;\nint b;\nint c;\n"));
    assert_eq!(
        length("int f(S* a = {\n}, int b = 1) { return 1; }\n"),
        length("int a;\nint b;\n")
    );
}

#[test]
fn short_functions_are_not_clones_because_of_pointers_to_members() {
    let repo = TempRepo::new("around-short");
    for call in ["(s->*p)", "(s->p)"] {
        let calls: String = (1..=4)
            .map(|value| format!("  {call}({value});\n"))
            .collect();
        let source = format!("void f(S* s, int (S::*p)(int)) {{\n{calls}  use(i);\n  i++;\n}}\n");
        repo.write("src/a.cpp", &source);
        repo.write("src/b.cpp", &source);
        assert_eq!(check(&repo), BTreeMap::new(), "{call}");
    }
}

#[test]
fn a_readable_function_next_to_unreadable_code_is_still_a_clone() {
    let lines: String = (0..18)
        .map(|line| format!("    k += offset({line}, s->m);\n"))
        .collect();
    let function = format!(
        "  int dup(S* s, int k) {{\n    int S::*m = &S::m;\n{lines}    return k;\n  }}\n}};\n"
    );
    let repo = TempRepo::new("around-readable-clone");
    repo.write("src/a.cpp", format!("struct Z {{\n{function}"));
    repo.write(
        "src/b.cpp",
        format!("#if FOO\nstruct Z : A {{\n#else\nstruct Z {{\n#endif\n{function}"),
    );
    let found = check(&repo);
    for file in ["src/a.cpp", "src/b.cpp"] {
        assert!(
            found[file]
                .keys()
                .any(|(metric, _)| metric == "exact_clones"),
            "{found:?}"
        );
    }
}

#[test]
fn deep_code_and_many_errors_are_measured_in_time() {
    let chain = format!(
        "fn f() {{ x{}; }}\nfn g() {{ let = ; }}\n",
        ".unwrap()".repeat(1000)
    );
    let nested = format!(
        "fn f() {{ {}{} }}\nfn g() {{ let = ; }}\n",
        "{ x.unwrap(); ".repeat(500),
        "}".repeat(500)
    );
    let suppressions = format!(
        "fn f() {{\n{}}}\n",
        "let = ;\n// pierzu-ignore stubs: r\nx();\n".repeat(3000)
    );
    let casts = format!(
        "int x = {} 1;\nvoid g(R* r) {{ (r->*(e))(); }}\n",
        "(int)a +".repeat(500)
    );
    let initializer = format!(
        "int t[] = {{\n{}1}};\nvoid g(R* r) {{ (r->*(e))(); }}\n",
        "(int)a,\n".repeat(20_000)
    );
    for (name, file, source) in [
        ("chain", "src/a.rs", chain),
        ("nested", "src/a.rs", nested),
        ("suppressions", "src/a.rs", suppressions),
        ("casts", "src/a.cpp", casts),
        ("initializer", "src/a.cpp", initializer),
    ] {
        let start = std::time::Instant::now();
        default_findings(name, file, &source);
        assert!(
            start.elapsed().as_secs() < 20,
            "{name}: {:?}",
            start.elapsed()
        );
    }
}

/// Each of these is read with a word that is only imagined to be missing; `with_word` writes it.
#[test]
fn code_with_an_imagined_missing_word_is_measured_like_the_code_with_the_word() {
    let source = "\
void f(int a, S b = {}, S c = {1}) {\n  if (a) { abort(); }\n  int* p = (int*)q;\n}\n\
struct X {\n  X(S b = {}) { abort(); }\n  int m(S b = {}, int d = 1) const { exit(1); }\n};\n\
auto l = [](S b = {}) { abort(); };\nint global = (abort(), 1);\n";
    let with_word = source.replace("= {", "= S{");
    let measured = |name: &str, text: &str| {
        let repo = TempRepo::new(&format!("around-{name}"));
        repo.write(
            "pierzu.toml",
            "[metrics.parameter_count]\nwarn = 1\n[metrics.function_length]\nwarn = 1\n\
             [metrics.cyclomatic_complexity]\nwarn = 1\n[metrics.cognitive_complexity]\nwarn = 1\n",
        );
        repo.write("src/a.cpp", text);
        check(&repo)
    };
    let found = measured("imagined", source);
    assert_eq!(found, measured("written", &with_word));
    assert!(found["src/a.cpp"].len() > 12, "{found:#?}");

    let deleted = "void g() = delete;\nN& operator<<(N&, int) = delete;\nvoid f() { abort(); }\n";
    let declared = deleted.replace(" = delete", "");
    assert_eq!(
        measured("deleted", deleted),
        measured("declared", &declared)
    );
}

const PRESENCE: [&str; 7] = [
    "fake_implementations",
    "lint_suppressions",
    "panicking_shortcuts",
    "skipped_tests",
    "stubs",
    "swallowed_errors",
    "unsafe_code",
];

const MOST_BREAKS_PER_FILE: usize = 3;

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "rs" || extension == "cpp")
        {
            found.push(path);
        }
    }
    found.sort();
}

/// Breaks every fixture with code that is valid but unreadable, or plainly wrong, without unbalanced brackets.
#[test]
fn unreadable_statements_add_no_false_finding_and_lose_almost_none() {
    let mut paths = Vec::new();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    sources(&fixtures, &mut paths);
    let clean = TempRepo::new("around-fixtures-clean");
    let broken = TempRepo::new("around-fixtures-broken");
    let mut variants = Vec::new();
    for (at, path) in paths.iter().enumerate() {
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };
        let source = source.replace("\r\n", "\n");
        let extension = path.extension().unwrap().to_str().unwrap();
        let statement = if extension == "cpp" {
            "(r->*(event))(a);"
        } else {
            "let = = ;"
        };
        let name = format!("src/f{at}.{extension}");
        clean.write(&name, &source);
        let lines: Vec<&str> = source.lines().collect();
        let breaks: Vec<usize> = (1..=lines.len())
            .filter(|&line| lines[line - 1].ends_with([';', '{']))
            .collect();
        let step = breaks.len().div_ceil(MOST_BREAKS_PER_FILE).max(1);
        for &line in breaks.iter().step_by(step) {
            let variant = format!("src/f{at}_{line}.{extension}");
            let text = [&lines[..line], &[statement], &lines[line..]].concat();
            broken.write(&variant, text.join("\n") + "\n");
            variants.push((name.clone(), variant, line as u64));
        }
    }
    let truth = check(&clean);
    let found = check(&broken);
    let presence = |counts: Option<&Counts>, line_of: &dyn Fn(u64) -> u64| -> Counts {
        counts
            .into_iter()
            .flatten()
            .filter(|((metric, _), _)| PRESENCE.contains(&metric.as_str()))
            .map(|((metric, line), count)| ((metric.clone(), line_of(*line)), *count))
            .collect()
    };
    let (mut expected_count, mut kept_count, mut broken_count) = (0, 0, 0);
    let mut wrong = Vec::new();
    for (name, variant, line) in &variants {
        let is_broken = found
            .get(variant)
            .is_some_and(|counts| counts.keys().any(|(metric, _)| metric == "unreadable_code"));
        if !is_broken {
            continue;
        }
        broken_count += 1;
        let expected = presence(truth.get(name), &|at| at);
        let got = presence(found.get(variant), &|at| {
            if at > *line { at - 1 } else { at }
        });
        expected_count += expected.values().sum::<usize>();
        for (place, count) in &got {
            let real = expected.get(place).copied().unwrap_or(0);
            kept_count += real.min(*count);
            if *count > real {
                wrong.push((variant, place.clone()));
            }
        }
    }
    assert!(broken_count > 300, "{broken_count}");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(
        kept_count * 100 >= expected_count * 96,
        "kept {kept_count} of {expected_count}"
    );
}
