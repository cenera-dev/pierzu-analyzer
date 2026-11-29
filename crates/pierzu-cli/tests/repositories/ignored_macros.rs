//! `[cpp] ignored_macros`: listed names are read as blank space.

use crate::support::{TempRepo, pierzu, read, rows, stderr, stdout};
use serde_json::Value;

const SETTING: &str = "[cpp]\nignored_macros = [\"MYLIB_API\", \"MYLIB_UNUSED\"]\n";

fn repo_with(name: &str, path: &str, source: impl AsRef<[u8]>) -> TempRepo {
    let repo = TempRepo::new(&format!("ignored-macros-{name}"));
    repo.write("pierzu.toml", SETTING);
    repo.write(path, source);
    repo
}

fn report(repo: &TempRepo) -> Value {
    let output = pierzu(repo, &["check", ".", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    serde_json::from_str(&stdout(&output)).unwrap()
}

/// `line metric` of each finding.
fn findings(repo: &TempRepo) -> Vec<String> {
    report(repo)["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            format!(
                "{} {}",
                finding["line"],
                finding["metric"].as_str().unwrap()
            )
        })
        .collect()
}

#[track_caller]
fn assert_findings(name: &str, source: &str, expected: &[&str]) {
    let repo = repo_with(name, "src/a.cpp", source);
    assert_eq!(findings(&repo), expected, "{source}");
}

fn in_function(statement: &str) -> String {
    format!("void f() {{\n    {statement}\n}}\n")
}

const EXPORTED: &str = "\
class MYLIB_API Sink : public Base {
public:
    MYLIB_API void run() {
        abort();
    }
};
struct MYLIB_API [[nodiscard]] Status {};
MYLIB_API
template <class T> T twice(T x) { return x + x; }
extern \"C\" MYLIB_API void start();
";

#[test]
fn code_with_listed_macros_is_read_and_keeps_its_lines() {
    for path in ["src/a.cpp", "include/a.h", "include/a.hpp"] {
        let repo = repo_with("exported", path, EXPORTED);
        assert_eq!(findings(&repo), ["4 panicking_shortcuts"], "{path}");
        repo.write("pierzu.toml", "");
        assert!(
            findings(&repo)
                .iter()
                .any(|f| f.ends_with("unreadable_code")),
            "{path}"
        );
    }
}

#[test]
fn line_ends_and_encodings_change_nothing() {
    let with_crlf = EXPORTED.replace('\n', "\r\n");
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(with_crlf.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    let mut latin1 = b"// caf\xe9\xe9\xe9 \"\r\n".to_vec();
    latin1.extend(EXPORTED.bytes());
    let mut with_byte_order_mark = b"\xEF\xBB\xBF".to_vec();
    with_byte_order_mark.extend(EXPORTED.bytes());
    let cases = [
        (with_crlf.into_bytes(), "4 panicking_shortcuts"),
        (utf16, "4 panicking_shortcuts"),
        (latin1, "5 panicking_shortcuts"),
        (with_byte_order_mark, "4 panicking_shortcuts"),
    ];
    for (source, expected) in cases {
        let repo = repo_with("encodings", "src/a.cpp", source);
        assert_eq!(findings(&repo), [expected]);
    }
}

#[test]
fn a_fingerprint_is_the_same_with_and_without_the_macro() {
    let source = "MYLIB_API void f() {\n    (void) g();\n    abort(MYLIB_API code);\n    run((int*)MYLIB_API p);\n}\n";
    let without = source.replace("MYLIB_API ", "");
    let fingerprints = |source: &str| {
        let repo = repo_with("fingerprints", "src/a.cpp", source);
        rows(&report(&repo)["findings"], &["metric", "fingerprint"])
    };
    let with_macro = fingerprints(source);
    assert_eq!(with_macro.len(), 3);
    assert_eq!(with_macro, fingerprints(&without));
}

#[test]
fn the_baseline_reads_the_same_code_as_the_check() {
    let repo = repo_with("baseline", "src/a.cpp", EXPORTED);
    let output = pierzu(&repo, &["baseline", "."]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let baseline = read(&repo, ".pierzu/baseline.json");
    assert!(baseline.contains("\"panicking_shortcuts\""), "{baseline}");
    let check = pierzu(&repo, &["check", "."]);
    assert_eq!(check.status.code(), Some(0), "{}", stdout(&check));
    assert!(stdout(&check).contains("0 new"), "{}", stdout(&check));
}

#[test]
fn a_discarded_call_with_a_listed_macro_is_reported_like_any_other() {
    assert_findings("void", &in_function("(void) g();"), &["2 swallowed_errors"]);
    assert_findings(
        "void-before",
        &in_function("(void) MYLIB_API g();"),
        &["2 swallowed_errors"],
    );
    assert_findings(
        "void-argument",
        &in_function("(void) g(MYLIB_API x);"),
        &["2 swallowed_errors"],
    );
}

#[test]
fn a_line_with_only_a_listed_macro_ends_the_reach_of_a_suppression() {
    let comment = "// pierzu-ignore panicking_shortcuts: reason\n";
    let function = "void f() { abort(); }\n";
    assert_findings(
        "reach-macro-line",
        &format!("{comment}MYLIB_API\n{function}"),
        &["1 suppression_problem", "3 panicking_shortcuts"],
    );
    assert_findings(
        "reach-same-line",
        &format!("{comment}MYLIB_API {function}"),
        &[],
    );
}

#[test]
fn a_comment_after_a_listed_macro_starts_its_line() {
    assert_findings(
        "comment-after",
        "MYLIB_API // pierzu-ignore panicking_shortcuts: reason\nvoid f() { abort(); }\n",
        &[],
    );
}

#[test]
fn a_line_with_only_a_listed_macro_is_not_a_line_of_code() {
    let function = |line: &str| format!("void f() {{\n{}}}\n", line.repeat(30));
    let limit = "[metrics.function_length]\nwarn = 32\n";
    for (line, length) in [
        ("    MYLIB_API\n    g();\n", 32.0),
        ("    g();\n    g();\n", 62.0),
    ] {
        let repo = repo_with("lines", "src/a.cpp", function(line));
        repo.write("pierzu.toml", format!("{SETTING}{limit}"));
        let report = report(&repo);
        let finding = &report["findings"][0];
        assert_eq!(finding["metric"], "function_length");
        assert_eq!(finding["value"], length);
    }
}

#[test]
fn rust_files_and_unlisted_names_are_not_changed() {
    let repo = repo_with(
        "rust",
        "src/a.rs",
        "pub fn f() { MYLIB_API; MYLIB_API.unwrap(); }\n",
    );
    assert_eq!(findings(&repo), ["1 panicking_shortcuts"]);
    assert_findings(
        "unlisted",
        "OTHER_API void f() {}\n",
        &["1 unreadable_code"],
    );
}

#[test]
fn macros_in_conditions_and_before_lambda_parameters_stay_unread() {
    for source in [
        "void f() {\n    if MYLIB_API (a) { g(); }\n}\n",
        "void f() {\n    auto l = [] MYLIB_API (int x) { return x; };\n}\n",
    ] {
        assert_findings("unread", source, &["2 unreadable_code"]);
    }
}

#[test]
fn listing_a_macro_hides_nothing_in_code_that_uses_it_as_a_value() {
    for (name, source) in [
        (
            "slot-argument",
            "void f() { DECLARE(MYLIB_API, Foo); abort(); }\n",
        ),
        (
            "slot-declspec",
            "class __declspec(MYLIB_API) X { void f() { abort(); } };\n",
        ),
        (
            "slot-attribute",
            "class [[MYLIB_API]] X { void f() { abort(); } };\n",
        ),
        (
            "slot-template",
            "void f() { Foo<int, MYLIB_API> x; abort(); }\n",
        ),
        (
            "slot-element",
            "void f() { int x[] = {MYLIB_API, 1}; abort(); }\n",
        ),
        ("slot-value", "void f() { int x = MYLIB_API; abort(); }\n"),
        ("slot-operand", "void f() { g(a | MYLIB_API); abort(); }\n"),
        (
            "slot-case",
            "void f() { switch (a) { case MYLIB_API: abort(); } }\n",
        ),
        (
            "slot-cast",
            "void f() { int x = (int) MYLIB_API; abort(); }\n",
        ),
        (
            "slot-scoped",
            "class [[nodiscard, gnu::MYLIB_API]] X { void f() { abort(); } };\n",
        ),
        ("slot-parameter", "void f(MYLIB_API) { abort(); }\n"),
    ] {
        let listed = findings(&repo_with(name, "src/a.cpp", source));
        let unlisted_source = source.replace("MYLIB_API", "UNLISTED_");
        let unlisted_name = format!("{name}-unlisted");
        let unlisted = findings(&repo_with(&unlisted_name, "src/a.cpp", unlisted_source));
        assert_eq!(listed, unlisted, "{source}");
        assert!(
            listed.contains(&"1 panicking_shortcuts".to_owned()),
            "{source}"
        );
    }
    for (name, call) in [
        ("argument", "(void) g(MYLIB_API);"),
        ("template", "(void) g(T<MYLIB_API>());"),
        ("subscript", "(void) g(x[MYLIB_API]);"),
        ("braces", "(void) g(MYLIB_API{});"),
        ("element", "(void) g(std::pair{MYLIB_API, 1});"),
        (
            "lambda-parameter",
            "(void) run([](MYLIB_API int x) { use(x); });",
        ),
    ] {
        let name = format!("discarded-{name}");
        assert_findings(&name, &in_function(call), &["2 swallowed_errors"]);
    }
}

#[test]
fn code_that_uses_a_listed_name_as_a_value_or_a_type_is_reported_as_without_the_list() {
    let repo = TempRepo::new("ignored-macros-unchanged");
    let statements = [
        "if (a > (int) MYLIB_API) { b(); }",
        "x = (int)(unsigned) MYLIB_API;",
        "x = f(a > (int) MYLIB_API, 2);",
        "for (int i = 0; i > (int) MYLIB_API; i++) {}",
        "for (; MYLIB_API; ) {}",
        "if (x) (void) MYLIB_API;",
        "if (a) (b) MYLIB_API;",
        "if (a and (bool) MYLIB_API) { b(); }",
        "x = b or (int) MYLIB_API;",
        "b = not (bool) MYLIB_API;",
        "x = not MYLIB_API;",
        "new (p) MYLIB_API;",
        "x = sizeof(int) MYLIB_API;",
        "x = new MYLIB_API;",
        "if (x) MYLIB_API = 3;",
        "while (x) MYLIB_API, y();",
        "p = &X::operator+; (void) MYLIB_API;",
        "int const MYLIB_API = 3;",
        "int x{MYLIB_API};",
        "int x[] = {MYLIB_API, 1};",
        "Foo<int, MYLIB_API> x;",
        "switch (a) { case MYLIB_API: b(); }",
        "if (x) MYLIB_API; else y();",
        "do MYLIB_API; while (x);",
        "x = a ? MYLIB_API : b;",
        "x = a[MYLIB_API];",
        "ns::MYLIB_API y;",
        "goto MYLIB_API;",
        "auto l = [MYLIB_API] { return 1; };",
        "auto l = [](int y) { return MYLIB_API; };",
        "(void) send(Options{MYLIB_API});",
        "(void) std::max({MYLIB_API});",
        "(void) g(new T{MYLIB_API});",
        "(void) h<T{MYLIB_API}>();",
        "(void) g(MYLIB_API);",
        "try { g(); } catch (...) { MYLIB_API; }",
        "try { g(); } catch (MYLIB_API) {}",
        "enum { A, MYLIB_API, B };",
        "return MYLIB_API;",
    ];
    for (at, statement) in statements.iter().enumerate() {
        repo.write(
            &format!("src/statement_{at}.cpp"),
            format!("void f() {{\n    {statement}\n    abort();\n}}\n"),
        );
    }
    let declarations = [
        "template class MYLIB_API std::vector<int>;",
        "template class MYLIB_API Foo<int>;",
        "struct MYLIB_API final {};",
        "struct MYLIB_API {};",
        "class __declspec(MYLIB_API) X { void f() { abort(); } };",
        "class [[MYLIB_API]] X { void f() { abort(); } };",
        "class [[nodiscard, gnu::MYLIB_API]] X { void f() { abort(); } };",
        "template <class T> requires MYLIB_API void f(T) { abort(); }",
        "struct X { operator MYLIB_API const&() { abort(); } };",
        "enum MYLIB_API { A };",
        "namespace MYLIB_API { void f() { abort(); } }",
        "using MYLIB_API = int;",
    ];
    for (at, declaration) in declarations.iter().enumerate() {
        repo.write(
            &format!("src/declaration_{at}.cpp"),
            format!("{declaration}\n"),
        );
    }
    let all = |config: &str| {
        repo.write("pierzu.toml", config);
        rows(
            &report(&repo)["findings"],
            &["file", "fingerprint", "unit", "metric"],
        )
    };
    let unlisted = all("");
    assert_eq!(all(SETTING), unlisted);
    let aborts = unlisted
        .iter()
        .filter(|row| row.ends_with("panicking_shortcuts"));
    assert!(aborts.count() >= statements.len() - 5, "{unlisted:#?}");
}

#[test]
fn no_finding_is_lost_in_valid_code_when_its_export_macros_are_listed() {
    let repo = TempRepo::new("ignored-macros-valid");
    for (at, source) in [
        "class\n#ifdef X\nMYLIB_API\n#endif\nFoo { void f() { abort(); } };\n",
        "extern template MYLIB_API void g(int);\nvoid f() { abort(); }\n",
        "template MYLIB_API void g<int>(int);\nvoid f() { abort(); }\n",
        "void f() { (void) g((MYLIB_API unsigned) x); }\n",
        "template <class T> void f() { (void) g(requires (MYLIB_API T x) { x; }); }\n",
        "void f() { (void) g<MYLIB_API unsigned>(x); }\n",
        "#if X\nMYLIB_API\n#else\nstatic\n#endif\nvoid f() { abort(); }\n",
        "MYLIB_API extern template class X<long>;\nvoid zz() { abort(); }\n",
        "struct Q { LOG MYLIB_API void f() { abort(); } };\n",
        "struct Q { LOG MYLIB_API ~Q() { abort(); } };\n",
        "struct Q { static MYLIB_API LOG void f() { abort(); } };\n",
        "LOG MYLIB_API template <class T> struct Y { void f() { abort(); } };\n",
        "void f(int a) { switch MYLIB_API LOG (a) { case 1: abort(); } }\n",
        "struct Op { [[nodiscard]] MYLIB_API friend int plus(Op, Op) { abort(); return 1; } };\n",
        "struct Op { inline MYLIB_API friend Op operator+(Op, Op) { abort(); } };\n",
        "extern template void MYLIB_API __declspec(dllexport) tf<long>(long);\nvoid zz() { abort(); }\n",
    ]
    .iter()
    .enumerate()
    {
        repo.write(&format!("src/{at}.cpp"), source);
    }
    let all = |config: &str| {
        repo.write("pierzu.toml", config);
        let mut found = rows(&report(&repo)["findings"], &["file", "unit", "metric"]);
        found.retain(|row| !row.ends_with("unreadable_code"));
        found
    };
    let unlisted = all("");
    let listed = all(SETTING);
    let lost: Vec<_> = unlisted
        .iter()
        .filter(|row| !listed.contains(row))
        .collect();
    assert!(lost.is_empty(), "{lost:#?}");
    for at in [3, 4] {
        let file = format!("src/{at}.cpp");
        let found = listed.iter().find(|row| row.starts_with(&file));
        assert!(
            found.is_some_and(|row| row.ends_with("swallowed_errors")),
            "{file}: {listed:#?}"
        );
    }
}

#[test]
fn a_bad_name_stops_with_exit_code_2() {
    for name in ["MY-API", "class", "", "caf\u{e9}", "A$"] {
        let repo = repo_with("bad-name", "src/a.cpp", EXPORTED);
        repo.write(
            "pierzu.toml",
            format!("[cpp]\nignored_macros = [\"{name}\"]\n"),
        );
        for command in ["check", "baseline"] {
            let output = pierzu(&repo, &[command, "."]);
            assert_eq!(output.status.code(), Some(2), "{command} {name:?}");
            assert!(
                stderr(&output).contains("ignored_macros"),
                "{}",
                stderr(&output)
            );
        }
    }
}

#[test]
fn a_macro_inside_a_nested_body_says_nothing_about_the_discarded_result() {
    for (name, text) in [
        (
            "nested-one",
            "(void)run([] { MYLIB_API int x = 1; use(x); });",
        ),
        (
            "nested-two",
            "(void)run([] { if (a) { MYLIB_API int x = 1; } });",
        ),
    ] {
        assert_findings(name, &in_function(text), &["2 swallowed_errors"]);
    }
    for (name, text) in [
        ("nested-between", "(void)run([] {}, MYLIB_API x);"),
        ("nested-before", "(void)MYLIB_API run([] { use(); });"),
    ] {
        assert_findings(name, &in_function(text), &["2 swallowed_errors"]);
    }
}

#[test]
fn a_macro_after_a_signature_or_alone_is_not_changed() {
    for (name, source) in [
        (
            "after-catch",
            "void f() {\n    try { g(); } catch (...) MYLIB_API {}\n}\n",
        ),
        (
            "after-lambda",
            "void f() {\n    auto l = []() MYLIB_API { abort(); };\n}\n",
        ),
        ("after-parameters", "void f() MYLIB_API { abort(); }\n"),
        (
            "alone",
            "void f() {\n    try { g(); } catch (...) { MYLIB_API }\n}\n",
        ),
    ] {
        let repo = repo_with(name, "src/a.cpp", source);
        let listed = findings(&repo);
        repo.write("pierzu.toml", "");
        assert_eq!(listed, findings(&repo), "{source}");
    }
}

#[test]
fn the_members_of_an_exported_class_are_its_functions() {
    let source = "namespace app {\nclass MYLIB_API Foo { void f() { abort(); } };\n}\n";
    let repo = repo_with("class-members", "src/a.cpp", source);
    assert_eq!(
        rows(&report(&repo)["findings"], &["unit", "metric"]),
        ["app::Foo::f panicking_shortcuts"]
    );
}

#[test]
fn a_comment_after_code_and_a_listed_macro_does_not_start_its_line() {
    assert_findings(
        "comment-after-code",
        "void f() {\n    g(); MYLIB_API // pierzu-ignore panicking_shortcuts: reason\n    abort();\n}\n",
        &["2 suppression_problem", "3 panicking_shortcuts"],
    );
}

#[test]
fn an_exported_class_is_not_measured_as_a_function() {
    let source = format!(
        "class MYLIB_API Settings {{\n{}}};\n",
        "    int a;\n".repeat(80)
    );
    assert_findings("long-class", &source, &[]);
    let repo = repo_with("long-class-unlisted", "src/a.cpp", source);
    repo.write("pierzu.toml", "");
    assert_eq!(findings(&repo), ["1 function_length"]);
}

#[test]
fn a_macro_inside_any_nested_body_says_nothing_about_the_discarded_result() {
    for (name, with_macro) in [
        ("struct", "(void)f(new struct { MYLIB_API int x; });"),
        ("union", "(void)f(new union { MYLIB_API int x; });"),
        ("enum", "(void)f(sizeof(enum { MYLIB_API A, B }));"),
        ("requires", "(void)f(requires { MYLIB_API x; });"),
        (
            "requires-clause",
            "(void)f([](auto x) requires requires { MYLIB_API x; } {});",
        ),
        (
            "member-function",
            "(void)f([] { struct S { void m() { MYLIB_API int x; } }; });",
        ),
    ] {
        for source in [with_macro, &with_macro.replace("MYLIB_API", "")] {
            let name = format!("body-{name}");
            assert_findings(&name, &in_function(source), &["2 swallowed_errors"]);
        }
    }
}

#[test]
fn a_directive_does_not_stop_the_next_lines_from_being_read() {
    for line in ["#include <a/*b.h>", "#pragma region R\"(x"] {
        let source = format!("{line}\n{EXPORTED}");
        let expected = format!("{} panicking_shortcuts", source.lines().count() - 6);
        assert_findings("directive", &source, &[&expected]);
    }
}
