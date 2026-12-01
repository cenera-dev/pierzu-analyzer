//! `pierzu-harness fixtures [dir]`: runs every metric on `dir/<metric>/` (default `fixtures`) and reports mismatches,
//! for the languages in `CHECKED_LANGUAGES`.
//!
//! `pierzu-harness corpus <folder>...`: prints what Pierzu measures and finds in each project.

use pierzu_harness::corpus::{self, Build};
use pierzu_harness::{CHECKED_LANGUAGES, check_fixture};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE_ERROR: u8 = 2;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next().unwrap_or_default();
    let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    match (command.to_str(), &paths[..]) {
        (Some("fixtures"), []) => check_fixtures(Path::new("fixtures")),
        (Some("fixtures"), [root]) => check_fixtures(root),
        (Some("corpus"), [_, ..]) => measure_corpus(&paths),
        _ => {
            eprintln!("usage: pierzu-harness fixtures [dir] | corpus <folder>...");
            ExitCode::from(USAGE_ERROR)
        }
    }
}

fn check_fixtures(root: &Path) -> ExitCode {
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
    exit_code(failed)
}

fn measure_corpus(folders: &[PathBuf]) -> ExitCode {
    if let Some(missing) = folders.iter().find(|folder| !folder.is_dir()) {
        eprintln!("{}: not a folder", missing.display());
        return ExitCode::from(USAGE_ERROR);
    }
    let pierzu = match corpus::build_pierzu(Build::Release) {
        Ok(pierzu) => pierzu,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(USAGE_ERROR);
        }
    };
    let result = corpus::run(&pierzu, folders);
    print!("{}", result.table);
    for failure in &result.failures {
        println!("\nFAIL {failure}");
    }
    exit_code(!result.failures.is_empty())
}

fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
