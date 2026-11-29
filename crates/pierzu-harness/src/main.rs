//! `pierzu-harness fixtures [dir]`: runs every metric on `dir/<metric>/` (default `fixtures`) and reports mismatches,
//! for the languages in `CHECKED_LANGUAGES`.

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
    for metric in pierzu_metrics::all() {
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
