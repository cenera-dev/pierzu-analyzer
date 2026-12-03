// Integration tests always build with `cfg(test)`; writing it lets clippy.toml's test allowance cover the helpers.
#![cfg(test)]

use pierzu_core::Severity;
use pierzu_harness::corpus::{self, Build};
use pierzu_harness::evaluation::{self, CheckScore, Evaluation, Weight};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const STUB_BASE: &str = "pub fn total(prices: &[u32]) -> u32 {\n    prices.iter().sum()\n}\n";
const STUB_CHANGE: &str = "pub fn total(prices: &[u32]) -> u32 {\n    prices.iter().sum()\n}\n\n\
                           pub fn export(prices: &[u32]) -> String {\n    todo!()\n}\n";
const FIXED_CHANGE: &str =
    "pub fn total(prices: &[u32]) -> u32 {\n    prices.iter().copied().sum()\n}\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("evaluation-{name}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.0.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write_case(folder: &Folder, name: &str, change: &str, expected: &str) {
    let case = format!("cases/stubs/{name}");
    folder.write(&format!("{case}/base/src/lib.rs"), STUB_BASE);
    folder.write(&format!("{case}/change/src/lib.rs"), change);
    folder.write(&format!("{case}/expected.json"), expected);
}

fn pierzu() -> &'static Path {
    static PIERZU: OnceLock<PathBuf> = OnceLock::new();
    PIERZU.get_or_init(|| corpus::build_pierzu(Build::Debug).unwrap())
}

fn evaluate(folder: &Folder) -> Evaluation {
    let work = folder.0.join("work");
    evaluation::run(pierzu(), &folder.0, &work, &[]).unwrap()
}

fn only_score(evaluation: &Evaluation) -> &CheckScore {
    match &evaluation.scores[..] {
        [score] => score,
        scores => panic!("one check expected: {scores:?}"),
    }
}

#[test]
fn planted_and_negative_cases_give_recall_and_false_findings() {
    let folder = Folder::new("planted-and-negative");
    folder.write("corpus-labels.json", "[]");
    folder.write("triage.json", "[]");
    let planted = r#"{"check": "stubs", "description": "todo", "expected": [{"file": "src/lib.rs", "first_line": 5, "last_line": 7}]}"#;
    write_case(&folder, "planted", STUB_CHANGE, planted);
    let wrongly_planted = r#"{"check": "stubs", "description": "wrong place", "expected": [{"file": "src/lib.rs", "first_line": 1, "last_line": 3}]}"#;
    write_case(&folder, "wrong_place", STUB_CHANGE, wrongly_planted);
    let negative = r#"{"check": "stubs", "description": "fixed", "expected": []}"#;
    write_case(&folder, "negative", FIXED_CHANGE, negative);
    write_case(&folder, "negative_fires", STUB_CHANGE, negative);

    let evaluation = evaluate(&folder);

    assert_eq!(evaluation.failures, Vec::<String>::new());
    let score = only_score(&evaluation);
    assert_eq!((score.caught(), score.planted), (1, 2));
    assert_eq!((score.negative_cases_fired, score.negative_cases), (1, 2));
    assert_eq!(score.extra_reports, 1);
    assert_eq!(score.weight, Some(Weight::Finding(Severity::Error)));
    let html = evaluation.html();
    assert!(html.contains("<td><code>stubs</code></td><td>wrong_place</td>"));
    assert!(
        evaluation
            .summary()
            .contains("| stubs | 50% (1/2) | 1/2 | - |")
    );
}

#[test]
fn a_case_that_cannot_be_read_is_listed_and_the_others_still_count() {
    let folder = Folder::new("broken-case");
    folder.write("corpus-labels.json", "[]");
    folder.write("triage.json", "[]");
    write_case(&folder, "broken", STUB_CHANGE, "{\"check\": \"stubs\"}");
    write_case(
        &folder,
        "negative",
        FIXED_CHANGE,
        r#"{"check": "stubs", "description": "fixed", "expected": []}"#,
    );

    let evaluation = evaluate(&folder);

    assert_eq!(evaluation.failures.len(), 1);
    assert!(evaluation.failures[0].contains("missing field"));
    assert_eq!(only_score(&evaluation).negative_cases, 1);
}
