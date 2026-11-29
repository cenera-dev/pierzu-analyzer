//! Change scenarios: a baseline, a change in the working tree, then `pierzu check .`.

use crate::support::{TempRepo, branching, pierzu, read, rows, stderr, stdout, unwrapping};

/// Every finding of CX-01 from 6 up is a Warning, so values can go up and down without leaving the report.
const CONFIG: &str = "[metrics.CX-01]\nwarn = 6\n";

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
    let outcome = scenario("r1", &[("src/a.rs", &branching("old", 0))], |repo| {
        repo.write(
            "src/a.rs",
            format!("{}{}", branching("old", 0), branching("f", 11)),
        );
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_function_that_gets_worse_fails() {
    let outcome = scenario("r2", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("f", 14));
    });
    assert_eq!(outcome.counts, [0, 1, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_function_that_gets_better_passes() {
    let outcome = scenario("r3", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("f", 8));
    });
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
    let outcome = scenario("r4", &base, |repo| {
        repo.write("src/b.rs", branching("g", 1));
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.reported, ["src/a.rs a::f CX-01"]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_removed_unwrap_is_fixed() {
    let outcome = scenario("r5", &[("src/a.rs", &unwrapping("f", 1))], |repo| {
        repo.write("src/a.rs", unwrapping("f", 0));
    });
    assert_eq!(outcome.counts, [0, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_third_unwrap_is_one_new_finding() {
    let outcome = scenario("r6", &[("src/a.rs", &unwrapping("f", 2))], |repo| {
        repo.write("src/a.rs", unwrapping("f", 3));
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn moving_a_function_down_changes_nothing() {
    let base = format!("{}{}", branching("f", 11), unwrapping("g", 1));
    let outcome = scenario("r7", &[("src/a.rs", &base)], |repo| {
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
    let outcome = scenario("r8", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("renamed", 11));
    });
    assert_eq!(outcome.counts, [1, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn renaming_a_file_is_fixed_plus_new() {
    let outcome = scenario("r9", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.git(&["mv", "src/a.rs", "src/b.rs"]);
    });
    assert_eq!(outcome.counts, [1, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_suppressed_finding_is_counted_and_passes() {
    let outcome = scenario("r10", &[("src/a.rs", &branching("old", 0))], |repo| {
        let suppressed = format!(
            "// pierzu-ignore CX-01: a dispatch table\n{}",
            branching("f", 11)
        );
        repo.write("src/a.rs", format!("{}{suppressed}", branching("old", 0)));
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.suppressed, 1);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_suppression_without_a_reason_warns_and_the_finding_stays() {
    let outcome = scenario("r11", &[("src/a.rs", &branching("old", 0))], |repo| {
        let unexplained = format!("// pierzu-ignore CX-01\n{}", branching("f", 11));
        repo.write("src/a.rs", format!("{}{unexplained}", branching("old", 0)));
    });
    assert_eq!(outcome.counts, [2, 0, 0, 0], "the finding and PZ-SUPPRESS");
    assert!(
        outcome
            .reported
            .contains(&"src/a.rs a PZ-SUPPRESS".to_owned())
    );
    assert!(outcome.reported.contains(&"src/a.rs a::f CX-01".to_owned()));
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_new_info_finding_is_reported_but_passes() {
    let outcome = scenario("r12", &[("src/a.rs", &branching("old", 0))], |repo| {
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
            .contains(&"src/a.rs a::narrow EH-01".to_owned()),
        "{:?}",
        outcome.reported
    );
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_metric_whose_version_changed_is_compared_but_never_fails() {
    let repo = changed_repo("r13", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("f", 14));
    });
    let baseline = read(&repo, ".pierzu/baseline.json").replace("\"CX-01\": 1", "\"CX-01\": 0");
    repo.write(".pierzu/baseline.json", baseline);
    let outcome = check(&repo);
    assert_eq!(outcome.counts, [0, 1, 0, 0]);
    assert_eq!(outcome.exit, Some(0));
    let text = stdout(&pierzu(&repo, &["check", "."]));
    assert!(
        text.contains("notice: CX-01 changed from version 0 to 1"),
        "{text}"
    );
}

#[test]
fn a_change_to_the_lock_file_and_docs_only_changes_nothing() {
    let outcome = scenario("r14", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("Cargo.lock", "# 2000 lines\n".repeat(2000));
        repo.write("docs/guide.md", "Read me.\n");
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.reported, ["src/a.rs a::f CX-01"]);
    assert_eq!(outcome.exit, Some(0));
}

/// A parse error inside `f` keeps the base from measuring it; the head fixes it.
#[test]
fn fixing_a_parse_error_reports_its_findings_as_new() {
    let broken = branching("f", 11).replace("if a {}\n}", "if a {}\n    let = ;\n}");
    let outcome = scenario("r15", &[("src/a.rs", &broken)], |repo| {
        repo.write("src/a.rs", branching("f", 11));
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.reported, ["src/a.rs a::f CX-01"]);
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
    let misplaced = "    x.unwrap(); // pierzu-ignore ER-02: r\n";
    let unused = "    // pierzu-ignore ER-02: r\n    let a = 1;\n";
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
    let once = "// pierzu-ignore XX-01: r\nfn a() {}\n";
    let outcome = scenario("second-problem", &[("src/a.rs", once)], |repo| {
        let twice = format!("{once}// pierzu-ignore XX-01: r\nfn b() {{}}\n");
        repo.write("src/a.rs", twice);
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}
