//! `pierzu-harness fixtures [dir]`: runs every metric on `dir/<ID>/` (default `fixtures`) and reports mismatches,
//! for the languages in `CHECKED_LANGUAGES`.

use pierzu_core::Scope;
use pierzu_harness::{CHECKED_LANGUAGES, check_fixture};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("fixtures") {
        eprintln!("usage: pierzu-harness fixtures [dir]");
        return ExitCode::from(2);
    }
    let root = PathBuf::from(args.next().unwrap_or_else(|| "fixtures".to_owned()));
    let mut failed = false;
    // A diff metric measures a change, not files: its tests build temporary repositories (pierzu-cli's tests).
    let file_metrics = pierzu_metrics::all()
        .into_iter()
        .filter(|metric| metric.scope() != Scope::PerDiff);
    for metric in file_metrics {
        let id = metric.id();
        match check_fixture(metric, &root.join(id), CHECKED_LANGUAGES) {
            Ok(outcome) if outcome.passed() => println!("PASS {id}"),
            Ok(outcome) => {
                failed = true;
                print!("FAIL {id}\n{outcome}");
            }
            Err(error) => {
                failed = true;
                println!("FAIL {id}: {error}");
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
