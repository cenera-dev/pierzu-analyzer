//! Snapshots of the units extracted from `fixtures/_units/`.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::{ParsedFile, Unit};
use pierzu_lang::{Cpp, Language, Rust, parse_source};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/_units")
        .join(name);
    fs::read_to_string(path).unwrap()
}

/// Units of `fixture`, parsed as if it were the file at `path` in its crate (the path sets the module path).
fn units(language: &dyn Language, fixture_name: &str, path: &str) -> Vec<Unit> {
    let file = parse_source(language, PathBuf::from(path), fixture(fixture_name))
        .unwrap()
        .with_name_path(PathBuf::from(path));
    assert!(
        !file.has_parse_errors(),
        "{fixture_name} must parse cleanly"
    );
    language.extract_units(&file)
}

/// One line per unit: kind, name, line span and the line findings point at.
fn render(units: &[Unit]) -> String {
    let mut out = String::new();
    for unit in units {
        writeln!(
            out,
            "{:?} {} lines {}-{} name@{}{}",
            unit.kind,
            unit.name,
            unit.start_line,
            unit.end_line,
            unit.name_line,
            if unit.is_test { " test" } else { "" }
        )
        .unwrap();
    }
    out
}

#[test]
fn rust_units() {
    let cases = [
        ("free_and_nested.rs", "src/lib.rs"),
        ("impls.rs", "src/parser.rs"),
        ("modules.rs", "src/app/mod.rs"),
        ("duplicates.rs", "src/clock/sys.rs"),
        ("macros.rs", "src/main.rs"),
        ("test_code.rs", "src/clock.rs"),
    ];
    for (fixture_name, path) in cases {
        let name = fixture_name.trim_end_matches(".rs");
        insta::assert_snapshot!(name, render(&units(&Rust, fixture_name, path)));
    }
}

#[test]
fn cpp_units() {
    for fixture_name in ["classes.cpp", "declarators.cpp", "tests_and_overloads.cpp"] {
        let name = fixture_name.replace('.', "_");
        let units = units(&Cpp, fixture_name, &format!("src/{fixture_name}"));
        insta::assert_snapshot!(name, render(&units));
    }
}

#[test]
fn node_bytes_find_the_function_node_while_bytes_include_attributes() {
    let source = "#[inline]\nfn f() {}\n";
    let file = parse_source(&Rust, PathBuf::from("a.rs"), source.to_string()).unwrap();
    let unit = &Rust.extract_units(&file)[1];
    assert_eq!(&source[unit.bytes.clone()], "#[inline]\nfn f() {}");
    let node = file
        .tree()
        .root_node()
        .descendant_for_byte_range(unit.node_bytes.start, unit.node_bytes.end)
        .unwrap();
    assert_eq!(node.kind(), "function_item");
}

#[test]
fn parsed_files_honour_the_errors_their_language_accepts() {
    let catch2 = "TEST_CASE(\"a\") { REQUIRE(1); }\n";
    let file = parse_source(&Cpp, PathBuf::from("a.cpp"), catch2.to_string()).unwrap();
    assert!(file.tree().root_node().has_error());
    assert!(!file.has_parse_errors());
    assert!(
        file.first_unaccepted_error(file.tree().root_node())
            .is_none()
    );

    let broken = "TEST_CASE(\"a\") {}\nint main( {\n";
    let file = parse_source(&Cpp, PathBuf::from("b.cpp"), broken.to_string()).unwrap();
    let error = file
        .first_unaccepted_error(file.tree().root_node())
        .unwrap();
    assert_eq!(error.start_position().row, 1);
}

#[test]
fn cpp_functions_that_return_arrays_by_reference_or_pointer_are_units() {
    let declared = "struct S { int a; };\nstruct X;\nint x[2];\nint y[2][3];\n";
    for (source, name, parameters) in [
        ("int (&f(int a))[2] { return x; }", "f", 1),
        ("int (*f(int a, int b))[2] { return &x; }", "f", 2),
        ("int (&f(int a))[2][3] { return y; }", "f", 1),
        (
            "int (&&f())[2] { return static_cast<int (&&)[2]>(x); }",
            "f",
            0,
        ),
        ("const int (&f(int a))[2] { return x; }", "f", 1),
        ("int (& /*c*/ f(int a))[2] { return x; }", "f", 1),
        ("int (&f(S b = {}))[2] { return x; }", "f", 1),
        (
            "template <class T, int N> T (&f(T (&a)[N]))[N] { return a; }",
            "f",
            1,
        ),
        (
            "int (*(&f(int a, int b))[2])(double);\nint (*(&f(int a, int b))[2])(double) { throw 1; }",
            "f",
            2,
        ),
        ("struct Z { int (&f())[2] { return x; } };", "Z::f", 0),
        (
            "struct Z { const int (&f() const)[2] { return x; } };",
            "Z::f",
            0,
        ),
        (
            "namespace n { int (&f(int a))[2] { return x; } }",
            "n::f",
            1,
        ),
    ] {
        let file = cpp(&format!("{declared}{source}\n"));
        let [unit] = &Cpp.function_units(&file)[..] else {
            panic!("not one unit: {source}");
        };
        let bytes = &unit.node_bytes;
        let node = file
            .tree()
            .root_node()
            .descendant_for_byte_range(bytes.start, bytes.end);
        let found = Cpp.syntax().parameters(node.unwrap(), file.source()).len();
        assert_eq!((unit.name.as_str(), found), (name, parameters), "{source}");
    }
}

#[test]
fn cpp_arrays_are_not_units() {
    for source in [
        "int table[2] = {1, 2};",
        "int table[2]{};",
        "int one(int); int (*table[2])(int) = {};",
        "int (*table[2])(int){};",
        "int x[2]; int (&reference)[2] = x;",
        "int x[2]; int (*pointer)[2] = &x;",
        "struct Z { int table[2]{}; };",
    ] {
        assert!(Cpp.function_units(&cpp(source)).is_empty(), "{source}");
    }
}

fn cpp(source: &str) -> ParsedFile {
    let file = parse_source(&Cpp, PathBuf::from("a.cpp"), source.to_string()).unwrap();
    assert!(!file.has_parse_errors(), "{source}");
    file
}
