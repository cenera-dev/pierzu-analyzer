//! File discovery on a real directory tree.

// Helpers outside `#[test]` functions aren't covered by clippy.toml's test allowance; this whole file is a test.
#![allow(clippy::unwrap_used)]

use pierzu_lang::discover;
use std::fs;
use std::path::{Path, PathBuf};

/// A fresh directory holding `files` (path, content). It lives in the system temp folder, outside any git
/// repository, so this repo's own ignore files don't apply to it.
fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("pierzu-{name}-{}", std::process::id()));
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    for (path, content) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    root
}

fn found(root: &Path) -> Vec<String> {
    let discovery = discover(root);
    assert!(discovery.errors.is_empty(), "{:?}", discovery.errors);
    discovery
        .files
        .into_iter()
        .map(|file| file.relative)
        .collect()
}

#[test]
fn finds_rust_and_cpp_files_in_sorted_order_with_forward_slashes() {
    let root = project(
        "discover-sorted",
        &[
            ("src/z.rs", ""),
            ("src/a/mod.rs", ""),
            ("src/a.rs", ""),
            ("include/geo.H", ""),
            ("lib.cpp", ""),
            ("README.md", ""),
            ("Makefile", ""),
        ],
    );
    assert_eq!(
        found(&root),
        [
            "include/geo.H",
            "lib.cpp",
            "src/a.rs",
            "src/a/mod.rs",
            "src/z.rs"
        ]
    );
}

#[test]
fn reports_each_file_with_its_language_and_readable_path() {
    let root = project("discover-language", &[("src/main.rs", "fn main() {}")]);
    let files = discover(&root).files;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].language.name(), "rust");
    assert_eq!(files[0].path, root.join("src").join("main.rs"));
    assert_eq!(files[0].read().unwrap().as_deref(), Some("fn main() {}"));
}

#[test]
fn generated_files_read_as_nothing() {
    let root = project(
        "discover-generated",
        &[("src/proto.rs", "// @generated\nfn a() {}")],
    );
    let files = discover(&root).files;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].read().unwrap(), None);
}

#[test]
fn follows_gitignore_outside_a_git_repository() {
    let root = project(
        "discover-gitignore",
        &[
            (".gitignore", "ignored/\n*.gen.rs\n"),
            ("ignored/a.rs", ""),
            ("src/proto.gen.rs", ""),
            ("src/kept.rs", ""),
        ],
    );
    assert_eq!(found(&root), ["src/kept.rs"]);
}

#[test]
fn skips_build_output_and_hidden_directories() {
    let root = project(
        "discover-build-output",
        &[
            ("target/debug/build/out.rs", ""),
            (
                "tools/build-dir/CACHEDIR.TAG",
                "Signature: 8a477f597d28d172789f06886806bc55\n# cargo",
            ),
            ("tools/build-dir/out.rs", ""),
            // Without the signature the tag file means nothing.
            ("tools/fake-cache/CACHEDIR.TAG", "not a tag"),
            ("tools/fake-cache/kept.rs", ""),
            (".hidden/a.rs", ""),
            // A module called `target` below the root is source code, not build output.
            ("src/target/mod.rs", ""),
        ],
    );
    assert_eq!(
        found(&root),
        ["src/target/mod.rs", "tools/fake-cache/kept.rs"]
    );
}

#[test]
fn a_single_file_root_is_found_by_its_name() {
    let root = project("discover-single-file", &[("src/main.rs", "")]);
    assert_eq!(found(&root.join("src/main.rs")), ["main.rs"]);
}
