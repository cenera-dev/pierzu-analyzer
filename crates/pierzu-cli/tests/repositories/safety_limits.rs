//! Files over a safety limit are named and not measured, and the run goes on.

use crate::support::{TempRepo, pierzu, stderr, stdout, unwrapping};

const MEGABYTE: usize = 1024 * 1024;

#[test]
fn a_file_larger_than_ten_megabytes_is_named_and_not_measured() {
    let repo = TempRepo::new("limits-size");
    let line = "int value = 0;\n";
    repo.write("src/big.cpp", line.repeat(10 * MEGABYTE / line.len() + 1));
    repo.write("src/a.rs", unwrapping("f", 1));
    let output = pierzu(&repo, &["check", ".", "--format", "json"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let named = "src/big.cpp: larger than 10 MB, not analyzed";
    assert!(
        stderr(&output).contains(&format!("warning: {named}")),
        "{output:?}"
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["skipped"], serde_json::json!([named]));
    assert_eq!(
        report["summary"]["findings"], 1,
        "the other file is analyzed"
    );
    let measured = &report["summary"]["measured"];
    let lines = measured["lines"].as_u64().unwrap();
    assert!(lines > 600_000, "{measured}");
    assert!(
        measured["measured_lines"].as_u64().unwrap() < 10,
        "{measured}"
    );
    let output = pierzu(&repo, &["check", ".", "--min-coverage", "50"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn code_nested_up_to_the_limit_is_analyzed_and_deeper_code_is_named() {
    let repo = TempRepo::new("limits-nesting");
    let levels = 990;
    repo.write(
        "src/references.rs",
        format!("impl {}T {{ fn f() {{}} }}\n", "&".repeat(levels)),
    );
    repo.write(
        "src/paths.rs",
        format!(
            "impl {}T {{ fn f() {{ x.unwrap(); }} }}\n",
            "a::".repeat(levels)
        ),
    );
    let ifs = format!(
        "void f(int a) {{\n{}g();\n{}}}\n",
        "if (a) {\n".repeat(1000),
        "}\n".repeat(1000)
    );
    repo.write("src/ifs.cpp", ifs);
    let output = pierzu(&repo, &["check", "."]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let warnings = stderr(&output);
    let not_analyzed: Vec<&str> = warnings
        .lines()
        .filter(|line| line.contains("not analyzed"))
        .collect();
    assert_eq!(
        not_analyzed,
        ["pierzu: warning: src/ifs.cpp: nested more than 1,000 levels deep, not analyzed"]
    );
    assert!(
        stdout(&output)
            .starts_with("src/paths.rs  health 97/100\n  1  warning  panicking_shortcuts"),
        "{output:?}"
    );
}
