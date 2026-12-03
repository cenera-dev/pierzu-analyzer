//! Export macros that Pierzu finds by itself: read like the names in `[cpp] ignored_macros`.

use crate::support::{TempRepo, pierzu, stderr, stdout};
use serde_json::Value;

const EXPORT_HEADER: &str = "\
#ifndef MYLIB_EXPORT_H
#define MYLIB_EXPORT_H
#if defined(_WIN32)
#  ifdef MYLIB_BUILDING
#    define MYLIB_API __declspec(dllexport)
#  else
#    define MYLIB_API __declspec(dllimport)
#  endif
#elif defined(__GNUC__)
#  define MYLIB_API __attribute__((visibility(\"default\")))
#else
#  define MYLIB_API
#endif
#endif
";

const API_HEADER: &str = "\
#include \"export.h\"
#include <cstdlib>
MYLIB_API int mylib_version(void);
class MYLIB_API Sink {
public:
    void run() {
        abort();
    }
};
";

const OTHER_DEFINITION: &str = "\
#define MYLIB_API extern
MYLIB_API int mylib_version(void);
int user() { return mylib_version(); }
";

const FUNCTION_LIKE_DEFINITION: &str = "\
#define MYLIB_API(type) type
MYLIB_API(int) mylib_version(void);
int user() { return mylib_version(); }
";

fn library(name: &str) -> TempRepo {
    let repo = TempRepo::new(&format!("export-macros-{name}"));
    repo.write("include/mylib/export.h", EXPORT_HEADER);
    repo.write("src/api.h", API_HEADER);
    repo
}

fn report(repo: &TempRepo, path: &str) -> Value {
    let output = pierzu(repo, &["check", path, "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    serde_json::from_str(&stdout(&output)).unwrap()
}

/// The macros found, and `line metric` of each finding.
fn found_and_findings(repo: &TempRepo, path: &str) -> (Vec<String>, Vec<String>) {
    let report = report(repo, path);
    let names = report["summary"]["export_macros"].as_array().unwrap();
    let names = names.iter().map(|name| name.as_str().unwrap().to_owned());
    let findings = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            format!(
                "{} {}",
                finding["line"],
                finding["metric"].as_str().unwrap()
            )
        });
    (names.collect(), findings.collect())
}

const READ: [&str; 1] = ["7 panicking_shortcuts"];

fn is_unreadable(findings: &[String]) -> bool {
    findings.iter().any(|one| one.ends_with("unreadable_code"))
}

#[test]
fn a_macro_defined_only_as_an_export_mark_is_found_and_named() {
    let repo = library("found");
    let (found, findings) = found_and_findings(&repo, ".");
    assert_eq!(
        found,
        ["MYLIB_API"],
        "the include guard is not used in code"
    );
    assert_eq!(findings, READ);
    let text = stdout(&pierzu(&repo, &["check", "."]));
    assert!(
        text.contains("\nmeasured 100% of the code lines\nexport macros found: MYLIB_API\n"),
        "{text}"
    );
}

#[test]
fn a_header_outside_the_analyzed_folder_counts_unless_it_is_ignored() {
    let repo = library("outside");
    assert_eq!(found_and_findings(&repo, "src").1, READ);
    assert_eq!(found_and_findings(&repo, "src/api.h").1, READ);
    repo.write("pierzu.toml", "ignore = [\"include/\"]\n");
    let (found, findings) = found_and_findings(&repo, "src");
    assert!(found.is_empty());
    assert!(is_unreadable(&findings), "{findings:?}");
}

#[test]
fn one_other_definition_anywhere_and_the_macro_is_not_taken() {
    for (name, other) in [
        ("other", OTHER_DEFINITION),
        ("function-like", FUNCTION_LIKE_DEFINITION),
    ] {
        let repo = library(name);
        repo.write("tools/legacy.cpp", other);
        for path in [".", "src"] {
            let (found, findings) = found_and_findings(&repo, path);
            assert!(found.is_empty(), "{name} in {path}");
            assert!(is_unreadable(&findings), "{name} in {path}: {findings:?}");
        }
        repo.write("pierzu.toml", "[cpp]\nignored_macros = [\"MYLIB_API\"]\n");
        let (found, findings) = found_and_findings(&repo, "src/api.h");
        assert!(found.is_empty(), "{name}: a listed name is not found");
        assert_eq!(findings, READ, "{name}: a listed name is taken");
    }
}

#[test]
fn without_any_found_the_reports_name_none() {
    let repo = TempRepo::new("export-macros-none");
    repo.write("src/a.cpp", "int f() { return 1; }\n");
    repo.write(
        "src/old.h",
        "#define override\nstruct B { virtual void f(); };\nstruct D : B { void f() override; };\n",
    );
    let text = stdout(&pierzu(&repo, &["check", "."]));
    assert!(!text.contains("export macros"), "{text}");
    let (found, _) = found_and_findings(&repo, ".");
    assert!(found.is_empty());
}
