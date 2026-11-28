//! Snapshots of the units extracted from `fixtures/_units/`.

// Helpers outside `#[test]` functions aren't covered by clippy.toml's test allowance; this whole file is a test.
#![allow(clippy::unwrap_used)]

use pierzu_core::Unit;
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
        !language.has_parse_errors(&file),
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
            "{:?} {} lines {}-{} name@{}",
            unit.kind, unit.name, unit.start_line, unit.end_line, unit.name_line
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
