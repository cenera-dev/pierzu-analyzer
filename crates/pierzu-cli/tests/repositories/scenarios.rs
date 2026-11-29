//! Change scenarios: a baseline, a change in the working tree, then `pierzu check .`.

use crate::support::{TempRepo, branching, pierzu, read, rows, stderr, stdout, unwrapping};

/// Every finding of cyclomatic_complexity from 6 up is a Warning, so values can go up and down without leaving the report.
const CONFIG: &str = "[metrics.cyclomatic_complexity]\nwarn = 6\n";

/// What `check --format json` said.
struct Outcome {
    exit: Option<i32>,
    /// new, worse, improved, fixed.
    counts: [usize; 4],
    /// `file unit metric` of every reported finding.
    reported: Vec<String>,
    suppressed: u64,
}

fn changed_repo(name: &str, base: &[(&str, &str)], change: impl Fn(&TempRepo)) -> TempRepo {
    let repo = TempRepo::new(&format!("scenario-{name}"));
    repo.write("pierzu.toml", CONFIG);
    for (path, contents) in base {
        repo.write(path, contents);
    }
    repo.commit("base");
    let output = pierzu(&repo, &["baseline", "."]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    change(&repo);
    repo
}

fn scenario(name: &str, base: &[(&str, &str)], change: impl Fn(&TempRepo)) -> Outcome {
    check(&changed_repo(name, base, change))
}

fn check(repo: &TempRepo) -> Outcome {
    let output = pierzu(repo, &["check", ".", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|_| panic!("not JSON; stderr: {}", stderr(&output)));
    let count = |key: &str| json["ratchet"][key].as_array().map_or(0, Vec::len);
    let reported = rows(&json["findings"], &["file", "unit", "metric"]);
    Outcome {
        exit: output.status.code(),
        counts: [
            count("new"),
            count("worse"),
            count("improved"),
            count("fixed"),
        ],
        reported,
        suppressed: json["summary"]["suppressed"].as_u64().unwrap(),
    }
}

#[test]
fn a_new_complex_function_fails() {
    let outcome = scenario(
        "new-complex-function",
        &[("src/a.rs", &branching("old", 0))],
        |repo| {
            repo.write(
                "src/a.rs",
                format!("{}{}", branching("old", 0), branching("f", 11)),
            );
        },
    );
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_function_that_gets_worse_fails() {
    let outcome = scenario(
        "worse-function",
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("src/a.rs", branching("f", 14));
        },
    );
    assert_eq!(outcome.counts, [0, 1, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_function_that_gets_better_passes() {
    let outcome = scenario(
        "better-function",
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("src/a.rs", branching("f", 8));
        },
    );
    assert_eq!(outcome.counts, [0, 0, 1, 0]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn an_untouched_accepted_finding_passes() {
    let base = [
        ("src/a.rs", branching("f", 11)),
        ("src/b.rs", branching("g", 0)),
    ];
    let base: Vec<(&str, &str)> = base.iter().map(|(p, c)| (*p, c.as_str())).collect();
    let outcome = scenario("untouched", &base, |repo| {
        repo.write("src/b.rs", branching("g", 1));
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.reported, ["src/a.rs a::f cyclomatic_complexity"]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_removed_unwrap_is_fixed() {
    let outcome = scenario(
        "removed-unwrap",
        &[("src/a.rs", &unwrapping("f", 1))],
        |repo| {
            repo.write("src/a.rs", unwrapping("f", 0));
        },
    );
    assert_eq!(outcome.counts, [0, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_third_unwrap_is_one_new_finding() {
    let outcome = scenario(
        "third-unwrap",
        &[("src/a.rs", &unwrapping("f", 2))],
        |repo| {
            repo.write("src/a.rs", unwrapping("f", 3));
        },
    );
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn moving_a_function_down_changes_nothing() {
    let base = format!("{}{}", branching("f", 11), unwrapping("g", 1));
    let outcome = scenario("moved-function", &[("src/a.rs", &base)], |repo| {
        let padding = "// a comment that moves the code down\n".repeat(50);
        repo.write(
            "src/a.rs",
            format!("{padding}{}{}", unwrapping("g", 1), branching("f", 11)),
        );
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn renaming_a_function_is_fixed_plus_new() {
    let outcome = scenario(
        "renamed-function",
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("src/a.rs", branching("renamed", 11));
        },
    );
    assert_eq!(outcome.counts, [1, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn renaming_a_file_is_fixed_plus_new() {
    let outcome = scenario(
        "renamed-file",
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.git(&["mv", "src/a.rs", "src/b.rs"]);
        },
    );
    assert_eq!(outcome.counts, [1, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_suppressed_finding_is_counted_and_passes() {
    let outcome = scenario(
        "suppressed",
        &[("src/a.rs", &branching("old", 0))],
        |repo| {
            let suppressed = format!(
                "// pierzu-ignore cyclomatic_complexity: a dispatch table\n{}",
                branching("f", 11)
            );
            repo.write("src/a.rs", format!("{}{suppressed}", branching("old", 0)));
        },
    );
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.suppressed, 1);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_suppression_without_a_reason_warns_and_the_finding_stays() {
    let outcome = scenario(
        "suppression-without-reason",
        &[("src/a.rs", &branching("old", 0))],
        |repo| {
            let unexplained = format!(
                "// pierzu-ignore cyclomatic_complexity\n{}",
                branching("f", 11)
            );
            repo.write("src/a.rs", format!("{}{unexplained}", branching("old", 0)));
        },
    );
    assert_eq!(
        outcome.counts,
        [2, 0, 0, 0],
        "the finding and suppression_problem"
    );
    assert!(
        outcome
            .reported
            .contains(&"src/a.rs a suppression_problem".to_owned())
    );
    assert!(
        outcome
            .reported
            .contains(&"src/a.rs a::f cyclomatic_complexity".to_owned())
    );
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_new_info_finding_is_reported_but_passes() {
    let outcome = scenario("new-info", &[("src/a.rs", &branching("old", 0))], |repo| {
        repo.write(
            "src/a.rs",
            format!(
                "{}pub fn narrow(x: u32) -> u8 {{\n    x as u8\n}}\n",
                branching("old", 0)
            ),
        );
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert!(
        outcome
            .reported
            .contains(&"src/a.rs a::narrow unsafe_code".to_owned()),
        "{:?}",
        outcome.reported
    );
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_metric_whose_version_changed_is_compared_but_never_fails() {
    let repo = changed_repo(
        "metric-version-changed",
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("src/a.rs", branching("f", 14));
        },
    );
    let baseline = read(&repo, ".pierzu/baseline.json").replace(
        "\"cyclomatic_complexity\": 1",
        "\"cyclomatic_complexity\": 0",
    );
    repo.write(".pierzu/baseline.json", baseline);
    let outcome = check(&repo);
    assert_eq!(outcome.counts, [0, 1, 0, 0]);
    assert_eq!(outcome.exit, Some(0));
    let text = stdout(&pierzu(&repo, &["check", "."]));
    assert!(
        text.contains("notice: cyclomatic_complexity changed from version 0 to 1"),
        "{text}"
    );
}

#[test]
fn a_change_to_the_lock_file_and_docs_only_changes_nothing() {
    let outcome = scenario(
        "lock-file-and-docs",
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("Cargo.lock", "# 2000 lines\n".repeat(2000));
            repo.write("docs/guide.md", "Read me.\n");
        },
    );
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.reported, ["src/a.rs a::f cyclomatic_complexity"]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn fixing_a_parse_error_reports_its_findings_as_new() {
    let broken = branching("f", 11).replace("if a {}\n}", "if a {}\n    let = ;\n}");
    let outcome = scenario("fixed-parse-error", &[("src/a.rs", &broken)], |repo| {
        repo.write("src/a.rs", branching("f", 11));
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.reported, ["src/a.rs a::f cyclomatic_complexity"]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn an_accepted_finding_in_a_file_now_generated_is_fixed() {
    let outcome = scenario(
        "now-generated",
        &[
            ("src/a.rs", &branching("f", 11)),
            ("src/b.rs", &branching("g", 0)),
        ],
        |repo| {
            repo.write("src/a.rs", format!("// @generated\n{}", branching("f", 11)));
        },
    );
    assert_eq!(outcome.counts, [0, 0, 0, 1], "{:?}", outcome.reported);
}

#[test]
fn adding_or_removing_an_unused_suppression_does_not_renumber_an_accepted_problem() {
    let misplaced = "    x.unwrap(); // pierzu-ignore panicking_shortcuts: r\n";
    let unused = "    // pierzu-ignore panicking_shortcuts: r\n    let a = 1;\n";
    let function = |body: &str| format!("pub fn f(x: Option<u8>) {{\n{body}}}\n");
    let with_unused = function(&format!("{unused}{misplaced}"));
    let without = function(misplaced);
    for (name, before, after) in [
        ("unused-removed", &with_unused, &without),
        ("unused-added", &without, &with_unused),
    ] {
        let outcome = scenario(name, &[("src/a.rs", before)], |repo| {
            repo.write("src/a.rs", after);
        });
        assert_eq!(outcome.counts, [0, 0, 0, 0], "{name}");
        assert_eq!(outcome.exit, Some(0), "{name}");
    }
}

#[test]
fn a_second_identical_suppression_problem_is_new() {
    let once = "// pierzu-ignore no_such_metric: r\nfn a() {}\n";
    let outcome = scenario("second-problem", &[("src/a.rs", once)], |repo| {
        let twice = format!("{once}// pierzu-ignore no_such_metric: r\nfn b() {{}}\n");
        repo.write("src/a.rs", twice);
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}
