//! How long Pierzu takes on a generated C++ project of 1,000 files: a check of the whole project must stay within a
//! fixed time, and a check of a change within twice the time of the whole check and one second.
//!
//! Only a release build measures what users see, so the test is ignored by default:
//! `cargo test --release -p pierzu-cli --test changed_since -- --ignored time_budget --nocapture`.

use super::{Sandbox, pierzu_in};
use std::path::Path;
use std::time::{Duration, Instant};

const FILES: usize = 1000;
const CHANGED_FILES: usize = 20;
const RUNS: usize = 3;
/// Far above what a laptop needs, so that a slower CI machine passes.
const WHOLE_PROJECT_BUDGET: Duration = Duration::from_secs(5);

/// About 55 lines of C++ with classes, branches, loops and a few findings, different in each file.
fn source(number: usize, changed: bool) -> String {
    let extra = if changed {
        "    if (n > 7) { total += n * 3; }\n"
    } else {
        ""
    };
    format!(
        r#"#include <vector>
#include <string>

namespace module{number} {{

class Shape{number} {{
public:
    explicit Shape{number}(int size) : size_(size) {{}}
    int area() const {{ return size_ * size_; }}
    int perimeter() const {{ return 4 * size_; }}

private:
    int size_;
}};

int total{number}(const std::vector<int>& values) {{
    int total = 0;
    for (int n : values) {{
        if (n > 10) {{
            total += n;
        }} else if (n < 0) {{
            total -= n;
        }} else {{
            total += 1;
        }}
{extra}    }}
    return total;
}}

std::string name{number}(int kind) {{
    switch (kind) {{
    case 0: return "zero";
    case 1: return "one";
    case 2: return "two";
    default: return "many";
    }}
}}

int scaled{number}(int value, int factor) {{
    int result = value;
    while (result < 1000 && factor > 1) {{
        result *= factor;
        if (result % 7 == 0) {{
            break;
        }}
    }}
    return result + static_cast<int>(value * 0.5);
}}

void store{number}(int* target, int value) {{
    if (target != nullptr) {{
        *target = value + {number};
    }}
}}

}}  // namespace module{number}
"#
    )
}

/// A repository whose last commit has the files, and a working tree where some of them changed.
fn project() -> Sandbox {
    let sandbox = Sandbox::empty();
    let write = |number: usize, changed: bool| {
        let path = format!("src/part{}/file{number}.cpp", number % 10);
        sandbox.write(&path, &source(number, changed));
    };
    (0..FILES).for_each(|number| write(number, false));
    sandbox.commit();
    (0..CHANGED_FILES).for_each(|number| write(number * (FILES / CHANGED_FILES), true));
    sandbox
}

/// `pierzu check . --format json <args>`: its time and its report.
fn check(root: &Path, args: &[&str]) -> (Duration, serde_json::Value) {
    let start = Instant::now();
    let output = pierzu_in(root, &[&["check", ".", "--format", "json"], args].concat());
    let time = start.elapsed();
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "{args:?}: {output:?}"
    );
    (time, serde_json::from_slice(&output.stdout).unwrap())
}

/// The median time of the runs, after one run that fills the file cache and gives the report.
fn median_time(root: &Path, args: &[&str]) -> (Duration, serde_json::Value) {
    let (_, report) = check(root, args);
    let mut times: Vec<Duration> = (0..RUNS).map(|_| check(root, args).0).collect();
    times.sort();
    (times[RUNS / 2], report)
}

#[test]
#[ignore = "measures a release build: cargo test --release -p pierzu-cli --test changed_since -- --ignored time_budget"]
fn checks_stay_within_their_time_budget() {
    if cfg!(debug_assertions) {
        panic!("measure a release build: add --release");
    }
    let project = project();
    let (whole, report) = median_time(project.path(), &[]);
    assert_eq!(report["summary"]["files"], FILES, "every file is analyzed");
    let lines = &report["summary"]["measured"]["lines"];
    let (change, report) = median_time(project.path(), &["--changed-since", "main"]);
    assert_eq!(
        &report["measured"]["lines"], lines,
        "the whole project is read"
    );
    println!("{FILES} files: whole project {whole:?}, change {change:?} (median of {RUNS} runs)");
    assert!(whole <= WHOLE_PROJECT_BUDGET, "whole project: {whole:?}");
    let change_budget = whole * 2 + Duration::from_secs(1);
    assert!(
        change <= change_budget,
        "change: {change:?}, more than {change_budget:?}"
    );
}
