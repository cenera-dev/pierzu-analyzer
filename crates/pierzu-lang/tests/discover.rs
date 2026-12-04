//! File discovery on a real directory tree.

// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_lang::{Limits, ParseSettings, PathPatterns, discover, discover_ignoring};
use std::fs;
use std::ops::Deref;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

/// A folder in the system temp folder, outside any git repository so this repo's own ignore files don't apply to
/// it. Removed on drop, so a failing test leaves nothing behind.
struct TempProject(PathBuf);

impl Deref for TempProject {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fresh folder holding `files` (path, content).
fn project(name: &str, files: &[(&str, &str)]) -> TempProject {
    let root = std::env::temp_dir().join(format!("pierzu-{name}-{}", std::process::id()));
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    let project = TempProject(root);
    for (path, content) in files {
        let path = project.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    project
}

#[test]
fn a_failing_test_leaves_no_folder_behind() {
    let mut path = PathBuf::new();
    let failure = catch_unwind(AssertUnwindSafe(|| {
        let root = project("discover-cleanup", &[("src/a.rs", "")]);
        path = root.to_path_buf();
        assert!(path.exists());
        panic!("on purpose");
    }));
    assert!(failure.is_err());
    assert!(!path.exists(), "{}", path.display());
}

fn found(root: &Path) -> Vec<String> {
    let discovery = discover(root).unwrap();
    assert!(discovery.errors.is_empty(), "{:?}", discovery.errors);
    discovery
        .files
        .into_iter()
        .map(|file| file.repo_path.to_string())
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
    let files = discover(&root).unwrap().files;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].language.name(), "rust");
    assert_eq!(files[0].path, root.join("src").join("main.rs"));
    assert_eq!(
        files[0].read(&Limits::default()).unwrap().as_deref(),
        Some("fn main() {}")
    );
}

#[test]
fn generated_files_read_as_nothing() {
    let root = project(
        "discover-generated",
        &[("src/proto.rs", "// @generated\nfn a() {}")],
    );
    let files = discover(&root).unwrap().files;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].read(&Limits::default()).unwrap(), None);
    assert!(files[0].parse(&ParseSettings::default()).unwrap().is_none());
}

#[test]
fn parsed_files_carry_the_relative_path() {
    let root = project("discover-parse", &[("src/main.rs", "fn main() {}")]);
    let parsed = discover(&root).unwrap().files[0]
        .parse(&ParseSettings::default())
        .unwrap()
        .unwrap();
    assert_eq!(parsed.path(), Path::new("src/main.rs"));
    assert!(!parsed.has_parse_errors());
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
fn outside_a_repository_paths_are_relative_to_the_analyzed_folder() {
    let root = project("discover-single-file", &[("src/main.rs", "")]);
    assert_eq!(found(&root.join("src")), ["main.rs"]);
    assert_eq!(found(&root.join("src/main.rs")), ["main.rs"]);
}

#[test]
fn inside_a_repository_paths_are_relative_to_its_root() {
    let root = project(
        "discover-repo-paths",
        &[(".git/HEAD", "ref: refs/heads/main\n"), ("src/a/b.rs", "")],
    );
    assert_eq!(found(&root), ["src/a/b.rs"]);
    assert_eq!(found(&root.join("src/a")), ["src/a/b.rs"]);
    assert_eq!(found(&root.join("src/a/b.rs")), ["src/a/b.rs"]);
    assert_eq!(found(&root.join("src/a/../a")), ["src/a/b.rs"]);
}

#[test]
fn a_repository_inside_an_ignored_hidden_folder_is_still_analyzed() {
    let root = project(
        "discover-nested-repo",
        &[
            (".git/HEAD", "ref: refs/heads/main\n"),
            (".gitignore", "*\n"),
            // Git never reads `.ignore` files.
            (".ignore", "*.rs\n"),
            (
                ".claude/worktrees/w/.git",
                "gitdir: ../../../.git/worktrees/w\n",
            ),
            (".claude/worktrees/w/.gitignore", "gen/\n"),
            (".claude/worktrees/w/src/a.rs", ""),
            (".claude/worktrees/w/src/gen/b.rs", ""),
        ],
    );
    let worktree = root.join(".claude/worktrees/w");
    assert_eq!(found(&worktree), ["src/a.rs"]);
    // Git semantics: the repository root's ignore rules apply to an analyzed subfolder.
    assert_eq!(found(&worktree.join("src")), ["src/a.rs"]);
}

#[test]
fn outside_a_repository_ignore_files_above_the_analyzed_folder_do_not_apply() {
    let root = project(
        "discover-ignored-parent",
        &[
            (".gitignore", "*\n"),
            (".cache/project/.gitignore", "gen/\n"),
            (".cache/project/src/a.rs", ""),
            (".cache/project/gen/b.rs", ""),
        ],
    );
    assert_eq!(found(&root.join(".cache/project")), ["src/a.rs"]);
}

#[test]
fn a_root_that_cannot_be_read_is_an_error() {
    let root = project("discover-missing-root", &[]);
    let missing = root.join("missing");
    let error = discover(&missing).unwrap_err().to_string();
    assert!(
        error.starts_with(&format!("{}: ", missing.display())),
        "{error}"
    );
}

/// Unit names of every file found from `root`, as `repo path: names`.
fn unit_names(root: &Path) -> Vec<String> {
    discover(root)
        .unwrap()
        .files
        .iter()
        .map(|file| {
            let parsed = file.parse(&ParseSettings::default()).unwrap().unwrap();
            let names: Vec<String> = file
                .language
                .extract_units(&parsed)
                .into_iter()
                .map(|unit| unit.name)
                .collect();
            format!("{}: {}", file.repo_path, names.join(", "))
        })
        .collect()
}

#[test]
fn rust_names_come_from_the_nearest_crate_whatever_folder_is_analyzed() {
    let root = project(
        "discover-crate-names",
        &[
            (".git/HEAD", "ref: refs/heads/main\n"),
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("crates/geo/Cargo.toml", "[package]\nname = \"geo\"\n"),
            ("crates/geo/src/lib.rs", "fn root() {}"),
            ("crates/geo/src/shape/area.rs", "fn area() {}"),
            ("crates/geo/src/bin/tool.rs", "fn main() {}"),
            ("crates/geo/tests/cli.rs", "fn cli() {}"),
            // Under a workspace-only manifest: in no crate, named by its stem.
            ("scripts/gen.rs", "fn gen() {}"),
        ],
    );
    assert_eq!(
        unit_names(&root),
        [
            "crates/geo/src/bin/tool.rs: crate, crate::main",
            "crates/geo/src/lib.rs: crate, crate::root",
            "crates/geo/src/shape/area.rs: shape::area, shape::area::area",
            "crates/geo/tests/cli.rs: tests::cli, tests::cli::cli",
            "scripts/gen.rs: gen, gen::gen",
        ]
    );
    assert_eq!(
        unit_names(&root.join("crates/geo/src/shape")),
        ["crates/geo/src/shape/area.rs: shape::area, shape::area::area"]
    );
    assert_eq!(
        unit_names(&root.join("crates/geo/src/shape/area.rs")),
        ["crates/geo/src/shape/area.rs: shape::area, shape::area::area"]
    );
}

#[test]
fn cpp_file_units_are_named_by_file_name() {
    let root = project("discover-cpp-names", &[("include/geo/util.h", "int f();")]);
    assert_eq!(unit_names(&root), ["include/geo/util.h: util.h"]);
}

#[test]
fn crate_manifests_are_read_as_toml() {
    let root = project(
        "discover-crate-manifests",
        &[
            ("bom/Cargo.toml", "\u{feff}[package]\nname = \"bom\"\n"),
            ("bom/src/lib.rs", "fn a() {}"),
            (
                "spaced/Cargo.toml",
                "[ package ] # the crate\nname = \"spaced\"\n",
            ),
            ("spaced/src/lib.rs", "fn b() {}"),
            ("dotted/Cargo.toml", "package.name = \"dotted\"\n"),
            ("dotted/src/lib.rs", "fn c() {}"),
            ("broken/Cargo.toml", "[package\n"),
            ("broken/src/lib.rs", "fn d() {}"),
        ],
    );
    assert_eq!(
        unit_names(&root),
        [
            "bom/src/lib.rs: crate, crate::a",
            // An unreadable manifest is no crate: the file is named by its stem.
            "broken/src/lib.rs: lib, lib::d",
            "dotted/src/lib.rs: crate, crate::c",
            "spaced/src/lib.rs: crate, crate::b",
        ]
    );
}

#[test]
fn the_crate_search_stops_at_the_repository_root() {
    let root = project(
        "discover-crate-boundary",
        &[
            // A crate around the repository must not name the repository's loose files.
            ("Cargo.toml", "[package]\nname = \"outside\"\n"),
            ("repo/.git/HEAD", "ref: refs/heads/main\n"),
            ("repo/scripts/gen.rs", "fn gen() {}"),
        ],
    );
    assert_eq!(
        unit_names(&root.join("repo")),
        ["scripts/gen.rs: gen, gen::gen"]
    );
}

#[test]
fn src_mod_rs_is_the_crate_root_module() {
    let root = project(
        "discover-src-mod",
        &[
            ("Cargo.toml", "[package]\nname = \"m\"\n"),
            ("src/mod.rs", "fn f() {}"),
        ],
    );
    assert_eq!(unit_names(&root), ["src/mod.rs: crate, crate::f"]);
}

/// Whether each unit of every file found from `root` is test code, as `repo path: flags`.
fn test_flags(root: &Path) -> Vec<String> {
    discover(root)
        .unwrap()
        .files
        .iter()
        .map(|file| {
            let parsed = file.parse(&ParseSettings::default()).unwrap().unwrap();
            let units = file.language.extract_units(&parsed);
            let flags: Vec<_> = units.iter().map(|unit| unit.is_test.to_string()).collect();
            format!("{}: {}", file.repo_path, flags.join(" "))
        })
        .collect()
}

#[test]
fn rust_files_in_test_directories_or_under_cfg_test_are_test_code() {
    let root = project(
        "discover-test-files",
        &[
            ("Cargo.toml", "[package]\nname = \"t\"\n"),
            ("src/lib.rs", "fn lib() {}"),
            ("src/only_tests.rs", "#![cfg(test)]\nfn helper() {}"),
            ("tests/cli.rs", "fn cli() {}"),
            ("benches/speed.rs", "fn speed() {}"),
            ("examples/demo.rs", "fn demo() {}"),
            ("src/examples/mod.rs", "fn production_module() {}"),
            ("src/clock/tests.rs", "fn out_of_line_test_module() {}"),
            ("src/clock/tests/mod.rs", "fn test_module_folder() {}"),
            ("src/clock/tests/helpers.rs", "fn test_helper() {}"),
        ],
    );
    assert_eq!(
        test_flags(&root),
        [
            "benches/speed.rs: true true",
            "examples/demo.rs: true true",
            "src/clock/tests.rs: true true",
            "src/clock/tests/helpers.rs: true true",
            "src/clock/tests/mod.rs: true true",
            "src/examples/mod.rs: false false",
            "src/lib.rs: false false",
            "src/only_tests.rs: true true",
            "tests/cli.rs: true true",
        ]
    );
}

#[test]
fn cpp_test_files_and_test_macro_bodies_are_test_code() {
    let root = project(
        "discover-cpp-test-files",
        &[
            ("src/geo.cpp", "int area() { return 1; }"),
            ("src/geo_test.cpp", "int helper() { return 1; }"),
            ("libs/geo/test/main.cpp", "int main() { return 0; }"),
            (
                "src/checks.cpp",
                "int f() { return 1; }\nTEST(Geo, Area) { struct L { void m() {} }; }",
            ),
        ],
    );
    assert_eq!(
        test_flags(&root),
        [
            "libs/geo/test/main.cpp: true true",
            "src/checks.cpp: false false",
            "src/geo.cpp: false false",
            "src/geo_test.cpp: true true",
        ]
    );
    // Folders above the project root say nothing about the project's files.
    assert_eq!(
        test_flags(&root.join("libs/geo/test")),
        ["main.cpp: false false"]
    );
}

#[test]
fn ignored_folders_are_skipped_unless_analyzed_by_name() {
    let root = project(
        "discover-ignoring",
        &[
            ("src/a.rs", ""),
            ("vendor/b.rs", ""),
            ("src/gen/c.rs", ""),
            (".git/HEAD", ""),
        ],
    );
    let ignored = PathPatterns::new(&root, &["vendor/".into(), "/src/gen/".into()]).unwrap();
    let paths = |analyzed: &Path| -> Vec<String> {
        discover_ignoring(analyzed, &ignored)
            .unwrap()
            .files
            .iter()
            .map(|file| file.repo_path.to_string())
            .collect()
    };
    assert_eq!(paths(&root), ["src/a.rs"]);
    assert_eq!(paths(&root.join("src").join("gen")), ["src/gen/c.rs"]);
}

#[test]
fn files_over_a_limit_are_not_analyzed_and_their_lines_are_not_measured() {
    let deep = format!("fn f() {}0{} }}\n", "{".repeat(12), "}".repeat(12));
    let root = project(
        "load-over-limit",
        &[
            (
                "src/big.rs",
                "fn a() {}\n\nfn b() {}\nfn c() {}\nfn d() {}\n",
            ),
            ("src/deep.rs", &deep),
            (
                "src/generated.rs",
                "// @generated\nfn a() {}\nfn b() {}\nfn c() {}\n",
            ),
            ("src/small.rs", "fn s() {}\n"),
            ("src/broken.cpp", "int f( {\n"),
        ],
    );
    let settings = ParseSettings {
        limits: Limits {
            largest_file_bytes: 40,
            deepest_nesting: 10,
            ..Limits::default()
        },
        ..ParseSettings::default()
    };
    let loaded = pierzu_lang::load(&root, &PathPatterns::default(), &settings).unwrap();
    let analyzed: Vec<&str> = loaded
        .files
        .iter()
        .map(|file| file.path().as_str())
        .collect();
    assert_eq!(analyzed, ["src/broken.cpp", "src/small.rs"]);
    assert_eq!(
        loaded.skipped(),
        [
            "src/big.rs: larger than 40 bytes, not analyzed",
            "src/deep.rs: nested more than 10 levels deep, not analyzed",
        ]
    );
    assert_eq!(loaded.unread_lines, 4 + 1);
}
