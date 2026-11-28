//! Pull-request scenarios: a base on `main`, a change on `feature`, then `pierzu check . --base main`, both
//! against the merge-base analyzed on the fly and against a baseline committed at the base.

use crate::support::{TempRepo, branching, pierzu, read, rows, stderr, stdout, unwrapping};

/// Every finding of CX-01 from 6 up is a Warning, so values can go up and down without leaving the report.
const CONFIG: &str = "[metrics.CX-01]\nwarn = 6\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    OnTheFly,
    Committed,
}

/// What `check --base main --format json` said.
#[derive(Debug, PartialEq)]
struct Outcome {
    exit: Option<i32>,
    /// new, worse, improved, fixed.
    counts: [usize; 4],
    /// `file unit metric` of every reported finding.
    reported: Vec<String>,
    suppressed: u64,
}

/// Builds `main` with `pierzu.toml` and `base`, branches `feature`, applies `change`, commits, and checks.
fn scenario(
    name: &str,
    mode: Mode,
    base: &[(&str, &str)],
    change: impl Fn(&TempRepo),
) -> (TempRepo, Outcome) {
    let repo = TempRepo::new(&format!("scenario-{name}-{mode:?}"));
    repo.write("pierzu.toml", CONFIG);
    for (path, contents) in base {
        repo.write(path, contents);
    }
    repo.commit("base");
    if mode == Mode::Committed {
        let output = pierzu(&repo, &["baseline", "."]);
        assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
        repo.commit("accept the base's findings");
    }
    repo.git(&["checkout", "--quiet", "-b", "feature"]);
    change(&repo);
    repo.commit("change");
    let outcome = check(&repo);
    (repo, outcome)
}

fn check(repo: &TempRepo) -> Outcome {
    let output = pierzu(repo, &["check", ".", "--base", "main", "--format", "json"]);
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

/// The scenario in both modes, which must agree; returns the outcome.
fn in_both_modes(name: &str, base: &[(&str, &str)], change: impl Fn(&TempRepo)) -> Outcome {
    let (_, on_the_fly) = scenario(name, Mode::OnTheFly, base, &change);
    let (_, committed) = scenario(name, Mode::Committed, base, &change);
    assert_eq!(on_the_fly, committed, "{name}: the two modes disagree");
    on_the_fly
}

#[test]
fn a_new_complex_function_fails() {
    let outcome = in_both_modes("r1", &[("src/a.rs", &branching("old", 0))], |repo| {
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
    let outcome = in_both_modes("r2", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("f", 14));
    });
    assert_eq!(outcome.counts, [0, 1, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_function_that_gets_better_passes() {
    let outcome = in_both_modes("r3", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("f", 8));
    });
    assert_eq!(outcome.counts, [0, 0, 1, 0]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn an_untouched_function_is_not_reported() {
    let base = [
        ("src/a.rs", branching("f", 11)),
        ("src/b.rs", branching("g", 0)),
    ];
    let base: Vec<(&str, &str)> = base.iter().map(|(p, c)| (*p, c.as_str())).collect();
    let outcome = in_both_modes("r4", &base, |repo| {
        repo.write("src/b.rs", branching("g", 1));
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(0));
    assert!(
        outcome
            .reported
            .iter()
            .all(|finding| !finding.starts_with("src/a.rs")),
        "a pre-existing finding in an untouched file is reported: {:?}",
        outcome.reported
    );
}

#[test]
fn a_removed_unwrap_is_fixed() {
    let outcome = in_both_modes("r5", &[("src/a.rs", &unwrapping("f", 1))], |repo| {
        repo.write("src/a.rs", unwrapping("f", 0));
    });
    assert_eq!(outcome.counts, [0, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn a_third_unwrap_is_one_new_finding() {
    let outcome = in_both_modes("r6", &[("src/a.rs", &unwrapping("f", 2))], |repo| {
        repo.write("src/a.rs", unwrapping("f", 3));
    });
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn moving_a_function_down_changes_nothing() {
    let base = format!("{}{}", branching("f", 11), unwrapping("g", 1));
    let outcome = in_both_modes("r7", &[("src/a.rs", &base)], |repo| {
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
    let outcome = in_both_modes("r8", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("src/a.rs", branching("renamed", 11));
    });
    assert_eq!(outcome.counts, [1, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn renaming_a_file_is_fixed_plus_new() {
    let outcome = in_both_modes("r9", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.git(&["mv", "src/a.rs", "src/b.rs"]);
    });
    assert_eq!(outcome.counts, [1, 0, 0, 1]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_suppressed_finding_is_counted_and_passes() {
    let outcome = in_both_modes("r10", &[("src/a.rs", &branching("old", 0))], |repo| {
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
    let outcome = in_both_modes("r11", &[("src/a.rs", &branching("old", 0))], |repo| {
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
    let outcome = in_both_modes("r12", &[("src/a.rs", &branching("old", 0))], |repo| {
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
    let (repo, _) = scenario(
        "r13",
        Mode::Committed,
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("src/a.rs", branching("f", 14));
        },
    );
    let baseline = read(&repo, ".pierzu/baseline.json").replace("\"CX-01\": 1", "\"CX-01\": 0");
    repo.write(".pierzu/baseline.json", baseline);
    let outcome = check(&repo);
    assert_eq!(outcome.counts, [0, 1, 0, 0]);
    assert_eq!(outcome.exit, Some(0));
    let text = stdout(&pierzu(&repo, &["check", ".", "--base", "main"]));
    assert!(
        text.contains("notice: CX-01 changed from version 0 to 1"),
        "{text}"
    );
}

#[test]
fn a_change_to_the_lock_file_and_docs_only_reports_nothing() {
    let outcome = in_both_modes("r14", &[("src/a.rs", &branching("f", 11))], |repo| {
        repo.write("Cargo.lock", "# 2000 lines\n".repeat(2000));
        repo.write("docs/guide.md", "Read me.\n");
    });
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert!(outcome.reported.is_empty(), "{:?}", outcome.reported);
    assert_eq!(outcome.exit, Some(0));
}

/// A parse error inside `f` keeps the base from measuring it; the head fixes it.
fn fixing_a_parse_error(mode: Mode) -> Outcome {
    let broken = branching("f", 11).replace("if a {}\n}", "if a {}\n    let = ;\n}");
    let (_, outcome) = scenario("r15", mode, &[("src/a.rs", &broken)], |repo| {
        repo.write("src/a.rs", branching("f", 11));
    });
    outcome
}

#[test]
fn fixing_a_parse_error_on_the_fly_excuses_what_the_base_missed() {
    let outcome = fixing_a_parse_error(Mode::OnTheFly);
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert!(
        !outcome
            .reported
            .iter()
            .any(|finding| finding.ends_with("PZ-PARSE"))
    );
    assert_eq!(outcome.exit, Some(0));
}

#[test]
fn fixing_a_parse_error_against_a_committed_baseline_reports_its_findings_as_new() {
    let outcome = fixing_a_parse_error(Mode::Committed);
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1));
}

#[test]
fn a_change_that_grows_the_baseline_passes_and_says_so() {
    let (repo, _) = scenario(
        "baseline-grows",
        Mode::Committed,
        &[("src/a.rs", &branching("old", 0))],
        |repo| {
            repo.write(
                "src/a.rs",
                format!("{}{}", branching("old", 0), branching("f", 11)),
            );
            pierzu(repo, &["baseline", "."]);
        },
    );
    let outcome = check(&repo);
    assert_eq!(outcome.counts, [0, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(0));
    let output = pierzu(&repo, &["check", ".", "--base", "main"]);
    let notice = "the baseline changes in this pull request: +1 entry, -0 entries, 0 values raised";
    assert!(
        stdout(&output).contains(&format!("  notice: {notice}\n")),
        "{}",
        stdout(&output)
    );
    assert!(
        stderr(&output).contains(&format!("pierzu: warning: {notice}")),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_change_that_accepts_its_own_regression_says_so() {
    let (repo, _) = scenario(
        "baseline-raised",
        Mode::Committed,
        &[("src/a.rs", &branching("f", 11))],
        |repo| {
            repo.write("src/a.rs", branching("f", 14));
            pierzu(repo, &["baseline", "."]);
        },
    );
    assert_eq!(check(&repo).exit, Some(0));
    let output = pierzu(&repo, &["check", ".", "--base", "main"]);
    assert!(
        stdout(&output).contains("+0 entries, -0 entries, 1 value raised"),
        "{}",
        stdout(&output)
    );
}

#[test]
fn an_uncommitted_baseline_edit_is_not_the_pull_requests() {
    let (repo, _) = scenario(
        "baseline-uncommitted",
        Mode::Committed,
        &[("src/a.rs", &branching("f", 11))],
        |repo| repo.write("src/b.rs", branching("g", 0)),
    );
    let edited = read(&repo, ".pierzu/baseline.json").replace("\"value\": 12.0", "\"value\": 14.0");
    assert_ne!(edited, read(&repo, ".pierzu/baseline.json"));
    repo.write(".pierzu/baseline.json", edited);
    let output = pierzu(&repo, &["check", ".", "--base", "main"]);
    assert!(
        !stderr(&output).contains("the baseline changes"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn an_unreadable_baseline_at_the_base_only_warns() {
    let (repo, _) = scenario(
        "baseline-broken-base",
        Mode::OnTheFly,
        &[
            ("src/a.rs", &branching("f", 0)),
            (".pierzu/baseline.json", "<<<<<<< conflict markers\n"),
        ],
        |repo| {
            repo.remove(".pierzu/baseline.json");
            pierzu(repo, &["baseline", "."]);
        },
    );
    let output = pierzu(&repo, &["check", ".", "--base", "main"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("the baseline's changes are not shown"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn a_file_generated_at_the_base_is_compared_normally() {
    let generated = format!("// @generated\n{}", branching("f", 1));
    let (_, outcome) = scenario(
        "was-generated",
        Mode::OnTheFly,
        &[("src/a.rs", &generated)],
        |repo| {
            repo.write("src/a.rs", branching("f", 11));
        },
    );
    assert_eq!(outcome.counts, [1, 0, 0, 0]);
    assert_eq!(outcome.exit, Some(1), "nothing excuses the new finding");
}

#[test]
fn an_accepted_finding_in_a_file_now_generated_is_fixed() {
    let (_, outcome) = scenario(
        "now-generated",
        Mode::Committed,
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
fn a_base_that_does_not_exist_is_a_tool_error() {
    let repo = TempRepo::new("scenario-r16");
    repo.write("src/a.rs", branching("f", 0));
    repo.commit("base");
    let output = pierzu(&repo, &["check", ".", "--base", "origin/main"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("base ref `origin/main` does not exist"),
        "{}",
        stderr(&output)
    );
}
